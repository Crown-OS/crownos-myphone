//! Each window command as the IPC request that carries it out, and the
//! reads that bring a device's published state up to date.

use std::time::Duration;

use crownlink_linux::{
    client::{Gained, calls_topic},
    ipc::proto::{
        self as proto, AudioOptions, CastOptions, DeviceId, Direction, Feature, FeatureSet,
        PageRequest, Topic, VideoLimits,
    },
};
use crownos_myphone_core::{
    bridge::link::{Action, BlobUse, Collection, LinkCommand, LinkEvent, Stream},
    model::{capture::CaptureOutcome, page::PAGE_LIMIT},
};

use crate::{
    LinkError,
    convert::{self, device_id, device_key},
    job::{Job, notice, refusal, request},
};

/// Commands and reads the daemon answers from what it holds.
const QUICK: Duration = Duration::from_secs(30);
/// A page the phone reads from its providers; crownlink gives up after 20 s
/// without progress.
const PAGE: Duration = Duration::from_secs(60);
/// A blob streamed from the phone; crownlink gives up after 30 s idle.
const BLOB: Duration = Duration::from_secs(300);
/// A position fix; crownlink waits 60 s.
const LOCATE: Duration = Duration::from_secs(90);
/// Requests someone has to approve, on the phone or on this computer;
/// crownlink waits 120 s.
const APPROVAL: Duration = Duration::from_secs(150);

/// The largest cast the phone is asked for: its own screen sets the rest.
const CAST_LIMITS: VideoLimits = VideoLimits {
    max_width: 1920,
    max_height: 1920,
    max_fps: 60,
};

fn page(cursor: Option<String>) -> PageRequest {
    PageRequest {
        cursor,
        limit: PAGE_LIMIT,
    }
}

fn done(action: Action) -> impl FnOnce(Result<(), LinkError>) -> Vec<LinkEvent> + Send {
    move |result| {
        vec![LinkEvent::Done {
            action,
            result: result.map_err(|error| error.to_string()),
        }]
    }
}

fn act<M>(args: M, patience: Duration, action: Action) -> Box<dyn Job>
where
    M: crownos_ipc::MethodMsg<Args = M, Reply = ()> + Send + 'static,
{
    request(args, patience, done(action))
}

const fn blob_feature(blob: BlobUse) -> Feature {
    match blob {
        BlobUse::ContactPhoto => Feature::Contacts,
        BlobUse::VoicemailAudio => Feature::CallHistory,
    }
}

/// Whose data `command` reads and the feature it belongs to; `None` for a
/// command that does something, whose outcome is told whatever happens.
pub(crate) const fn subject(command: &LinkCommand) -> Option<(DeviceId, Feature)> {
    let (device, feature) = match command {
        LinkCommand::Load {
            device,
            collection: Collection::Recents | Collection::Voicemail,
            ..
        } => (device, Feature::CallHistory),
        LinkCommand::Load {
            device,
            collection: Collection::Contacts,
            ..
        } => (device, Feature::Contacts),
        LinkCommand::FetchBlob { device, blob, .. } => (device, blob_feature(*blob)),
        LinkCommand::Locate { device } => (device, Feature::FindMy),
        LinkCommand::RefreshHeadsets { device } => (device, Feature::AudioHandoff),
        _ => return None,
    };
    Some((device_id(*device), feature))
}

/// The request `command` sends.
pub(crate) fn plan(command: LinkCommand) -> Box<dyn Job> {
    match command {
        LinkCommand::Load {
            device,
            collection,
            cursor,
        } => load(device_id(device), collection, cursor),
        LinkCommand::FetchBlob { device, blob, key } => {
            let args = proto::fetch_blob {
                id: device_id(device),
                feature: blob_feature(blob),
                key: key.clone(),
            };
            request(args, BLOB, move |file| {
                vec![LinkEvent::Blob {
                    device,
                    blob,
                    key,
                    file: file
                        .map(|file| file.path.into())
                        .map_err(|error| error.to_string()),
                }]
            })
        }
        LinkCommand::Dial { device, number } => act(
            proto::dial {
                id: device_id(device),
                number,
            },
            QUICK,
            Action::Dial,
        ),
        LinkCommand::Answer { call_id } => {
            act(proto::pickup_call { call_id }, QUICK, Action::Answer)
        }
        LinkCommand::Decline { call_id } => {
            act(proto::decline_call { call_id }, QUICK, Action::Decline)
        }
        LinkCommand::HangUp { call_id } => {
            act(proto::hangup_call { call_id }, QUICK, Action::HangUp)
        }
        LinkCommand::Ring { device } => act(
            proto::ring_device {
                id: device_id(device),
            },
            QUICK,
            Action::Ring,
        ),
        LinkCommand::StopRinging { device } => act(
            proto::stop_ringing {
                id: device_id(device),
            },
            QUICK,
            Action::StopRinging,
        ),
        LinkCommand::Locate { device } => request(
            proto::locate {
                id: device_id(device),
            },
            LOCATE,
            move |location| {
                vec![LinkEvent::Location {
                    device,
                    location: location
                        .map(convert::location)
                        .map_err(|error| error.to_string()),
                }]
            },
        ),
        LinkCommand::Start { device, stream } => start(device_id(device), stream),
        LinkCommand::Stop { device, service } => act(
            proto::stop {
                id: device_id(device),
                feature: convert::feature(service),
            },
            QUICK,
            Action::Stop(service),
        ),
        LinkCommand::MoveHeadset {
            device,
            address,
            to,
        } => act(
            proto::move_headset {
                id: device_id(device),
                address,
                to: convert::headset_owner(to),
            },
            APPROVAL,
            Action::MoveHeadset(to),
        ),
        LinkCommand::RefreshHeadsets { device } => headsets(device_id(device)),
        LinkCommand::ShareWifi { device, ssid } => act(
            proto::share_wifi {
                id: device_id(device),
                ssid,
            },
            APPROVAL,
            Action::ShareWifi,
        ),
        LinkCommand::RequestWifi { device, ssid } => act(
            proto::request_wifi {
                id: device_id(device),
                ssid,
            },
            APPROVAL,
            Action::RequestWifi,
        ),
        LinkCommand::Capture {
            device,
            kind,
            folder,
        } => match convert::capture_request(kind, &folder) {
            Ok(capture) => request(
                proto::capture {
                    id: device_id(device),
                    request: capture,
                },
                QUICK,
                move |capture| {
                    vec![LinkEvent::CaptureStarted {
                        device,
                        kind,
                        capture: capture.map_err(|error| error.to_string()),
                    }]
                },
            ),
            Err(error) => refusal(vec![LinkEvent::CaptureStarted {
                device,
                kind,
                capture: Err(error.to_string()),
            }]),
        },
        LinkCommand::CancelCapture { capture } => notice(proto::cancel_capture { capture }),
        LinkCommand::CheckCapture { capture } => request(
            proto::capture_status { capture },
            QUICK,
            move |status| match status.map(convert::capture_outcome) {
                Ok(CaptureOutcome::Pending) | Err(_) => Vec::new(),
                Ok(outcome) => vec![LinkEvent::CaptureFinished { capture, outcome }],
            },
        ),
        LinkCommand::LiveAction {
            device,
            activity,
            action,
        } => act(
            proto::live_activity_action {
                id: device_id(device),
                activity_id: activity,
                action_id: action,
            },
            QUICK,
            Action::LiveAction,
        ),
    }
}

fn load(id: DeviceId, collection: Collection, cursor: Option<String>) -> Box<dyn Job> {
    let device = device_key(id);
    let asked = cursor.clone();
    match collection {
        Collection::Recents => request(
            proto::call_log {
                id,
                page: page(cursor),
            },
            PAGE,
            move |page| {
                vec![LinkEvent::Recents {
                    device,
                    cursor: asked,
                    page: page
                        .map(convert::recents)
                        .map_err(|error| error.to_string()),
                }]
            },
        ),
        Collection::Voicemail => request(
            proto::voicemails {
                id,
                page: page(cursor),
            },
            PAGE,
            move |page| {
                vec![LinkEvent::Voicemails {
                    device,
                    cursor: asked,
                    page: page
                        .map(convert::voicemails)
                        .map_err(|error| error.to_string()),
                }]
            },
        ),
        Collection::Contacts => request(
            proto::contacts {
                id,
                page: page(cursor),
            },
            PAGE,
            move |page| {
                vec![LinkEvent::Contacts {
                    device,
                    cursor: asked,
                    page: page
                        .map(convert::contacts)
                        .map_err(|error| error.to_string()),
                }]
            },
        ),
    }
}

fn start(id: DeviceId, stream: Stream) -> Box<dyn Job> {
    let action = Action::Start(stream);
    match stream {
        Stream::Cast => act(
            proto::start_cast {
                id,
                options: CastOptions {
                    limits: CAST_LIMITS,
                },
            },
            QUICK,
            action,
        ),
        Stream::AudioHere | Stream::AudioOnPhone => {
            let direction = match stream {
                Stream::AudioOnPhone => Direction::ToPeer,
                _ => Direction::FromPeer,
            };
            act(
                proto::start_audio {
                    id,
                    options: AudioOptions { direction },
                },
                QUICK,
                action,
            )
        }
    }
}

fn headsets(id: DeviceId) -> Box<dyn Job> {
    let device = device_key(id);
    request(proto::audio_routes { id }, QUICK, move |routes| {
        vec![LinkEvent::PhoneHeadsets {
            device,
            headsets: routes.ok().flatten().map(convert::headsets),
        }]
    })
}

/// This computer's own headsets, read once per connection.
pub(crate) fn computer_headsets() -> Box<dyn Job> {
    request(proto::local_audio_routes {}, QUICK, |routes| {
        vec![LinkEvent::ComputerHeadsets(
            routes.map(convert::headsets).unwrap_or_default(),
        )]
    })
}

/// A read and the features its answer is about.
pub(crate) struct Read {
    pub(crate) features: FeatureSet,
    pub(crate) job: Box<dyn Job>,
}

/// Everything a device publishes for the features it began to share, which no
/// event replays: its counters, focus, activities, headsets and the calls it
/// is in. `shared` is all it shares now, since the counters come together.
pub(crate) fn read(gained: &Gained, shared: FeatureSet) -> Vec<Read> {
    let id = gained.link.device();
    let counted = FeatureSet::EMPTY
        .with(Feature::CallHistory)
        .with(Feature::Contacts);
    let mut reads = Vec::new();
    if !gained.features.intersection(counted).is_empty() {
        reads.push(Read {
            features: shared.intersection(counted),
            job: read_state(proto::collections { id }, move |collections| {
                convert::collections(id, collections, shared)
            }),
        });
    }
    let single = gained.features.iter().filter_map(|feature| {
        Some(Read {
            features: FeatureSet::EMPTY.with(feature),
            job: read_feature(id, feature)?,
        })
    });
    reads.extend(single);
    reads
}

fn read_feature(id: DeviceId, feature: Feature) -> Option<Box<dyn Job>> {
    let device = device_key(id);
    let job = match feature {
        Feature::Focus => read_state(proto::focus { id }, move |focus| LinkEvent::Focus {
            device,
            focus: focus.map(convert::focus),
        }),
        Feature::LiveActivities => read_state(proto::live_activities { id }, move |activities| {
            LinkEvent::Activities {
                device,
                activities: convert::activities(activities),
            }
        }),
        Feature::AudioHandoff => headsets(id),
        Feature::Calls => {
            let topic = Topic::Calls;
            read_state(proto::state { id, topic }, move |document| {
                LinkEvent::Calls {
                    device,
                    reports: calls_topic(document.as_deref())
                        .iter()
                        .map(convert::call_report)
                        .collect(),
                }
            })
        }
        _ => return None,
    };
    Some(job)
}

/// A read whose failure says nothing: what was known stays until the next.
fn read_state<M>(args: M, tell: impl FnOnce(M::Reply) -> LinkEvent + Send + 'static) -> Box<dyn Job>
where
    M: crownos_ipc::MethodMsg<Args = M> + Send + 'static,
    M::Reply: Send + 'static,
{
    request(args, QUICK, move |answer| {
        answer.ok().map(tell).into_iter().collect()
    })
}
