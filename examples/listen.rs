//! 音の見本を WAV で作る。 cargo run --example listen FOLDER
use std::{fs, path::Path};

use hakoniwa::{
    season::Festival,
    sound::{Cue, Mixer, Mood, RATE},
    villager::Who,
    visit::Visit,
    world::Weather,
};

fn write(path: &Path, samples: &[i16]) {
    let size = samples.len() as u32 * 2;
    let mut out = vec![];
    out.extend(b"RIFF");
    out.extend((36 + size).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(2u16.to_le_bytes());
    out.extend(RATE.to_le_bytes());
    out.extend((RATE * 4).to_le_bytes());
    out.extend(4u16.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend(size.to_le_bytes());
    out.extend(samples.iter().flat_map(|s| s.to_le_bytes()));
    fs::write(path, out).unwrap();
}

fn main() {
    let folder = std::path::PathBuf::from(std::env::args().nth(1).expect("FOLDER"));
    let mut music = vec![];
    for (hour, weather, festival) in [
        (12., Weather::Sunny, Some(Festival::Christmas)),
        (8., Weather::Sunny, None),
        (12., Weather::Sunny, None),
        (17., Weather::Sunny, None),
        (20., Weather::Sunny, None),
        (12., Weather::Rain, None),
    ] {
        let mut mixer = Mixer::new(1);
        mixer.set(Mood {
            hour,
            weather,
            festival,
            ..Mood::default()
        });
        let from = music.len();
        mixer.render(RATE as usize * 24, &mut music);
        // 終わりを、だんだん小さくする
        let end = music.len();
        let fade = RATE as usize * 4;
        for (i, sample) in music[from..].iter_mut().enumerate() {
            let left = (end - from - i) as f32 / fade as f32;
            *sample = (f32::from(*sample) * left.min(1.)) as i16;
        }
    }
    write(&folder.join("music.wav"), &music);

    // 行事とお客さんの曲を、1 つずつ
    let festivals = Festival::ALL.map(|f| (Some(f), None));
    let guests = Visit::ALL.map(|v| (None, Some(v)));
    for (festival, guest) in festivals.into_iter().chain(guests) {
        let mut mixer = Mixer::new(1);
        mixer.set(Mood {
            festival,
            guest,
            ..Mood::default()
        });
        let mut tune = vec![];
        mixer.render(RATE as usize * 20, &mut tune);
        let name = festival.map_or_else(|| format!("{:?}", guest.unwrap()), |f| format!("{f:?}"));
        write(&folder.join(format!("{name}.wav")), &tune);
    }

    let mut effects = vec![];
    let mut mixer = Mixer::new(1);
    mixer.set(Mood {
        hour: 5.5,
        ..Mood::default()
    });
    mixer.render(RATE as usize, &mut effects);
    for (cue, seconds) in [
        (Cue::Talk(Who::Mochi), 1.2),
        (Cue::Talk(Who::Sora), 1.2),
        (Cue::Found, 1.),
        (Cue::Caught, 2.),
        (Cue::Found, 1.),
        (Cue::Lost, 1.6),
        (Cue::Hammer, 0.6),
        (Cue::Hammer, 1.),
        (Cue::Harvest, 2.),
        (Cue::Built, 3.5),
        (Cue::Visit(Visit::Whale), 16.),
        (Cue::Visit(Visit::Birds), 8.),
        (Cue::Visit(Visit::Dolphins), 9.),
    ] {
        mixer.play(cue);
        mixer.render((RATE as f32 * seconds) as usize, &mut effects);
    }
    write(&folder.join("effects.wav"), &effects);
}
