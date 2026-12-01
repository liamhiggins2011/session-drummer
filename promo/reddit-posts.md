# Session Drummer: Reddit posts

Images are in this folder. Use `banner.png` as the main image, then `features.png` and `daws.png` in a gallery post. Replace `https://github.com/liamhiggins2011/session-drummer/releases/latest` with the GitHub Releases page.

Every post says the project was built with AI. Leave that line in. It's what keeps these posts within the rules where AI is allowed, and hiding it is what gets accounts banned.

---

## r/ClaudeAI (use the "Built with Claude" flair)

**Title:** I built a free virtual session drummer plug-in that works in any DAW (VST3/CLAP, Mac/Win/Linux) with Claude Code

I wanted something like Logic's Drummer that I could use outside Logic, so I built one with Claude Code.

You pick a drummer (there are 19 across 14 styles, and my default is a heavy grunge one), lay out your song sections, and drag a dot on an XY pad between simple/complex and soft/loud. It follows your DAW's tempo and plays a part with fills, ghost notes, crashes into choruses and a stop at the end.

It ships as VST3 and CLAP plug-ins, as a standalone app, and as a MIDI exporter for DAWs that won't load it. A real recorded kit is built in (130 hits from the Salamander Drumkit, CC BY-SA), so it works the moment you install it.

How the build went:
- It's Rust, using nih-plug for the plug-in side and egui for the interface. The app and plug-in share the same code.
- Claude cross-compiled the Mac and Windows versions from my Linux box in containers, so I never touched a Mac. I built that version for a friend who uses Ableton on a Mac.
- The fiddliest part was Linux packaging. Flatpak DAWs ship an older glibc and refused the first plug-in build, so we rebuilt it against an older Debian.
- The grooves are invented from scratch. I described how a drummer should play and Claude turned that into pattern rules.

Free and open source (GPL): https://github.com/liamhiggins2011/session-drummer/releases/latest

The Mac and Windows builds haven't been tried on real hardware yet, so reports from those systems are very welcome. I'd also like to hear whether it sounds like a person or a drum machine to you.

---

## r/SideProject

**Title:** Session Drummer: a free virtual drummer that plays along with your song in any DAW

Logic Pro has a "Drummer" track that plays a realistic part for your song. Nothing like it came with the DAWs I use, so I made one.

- Pick from 19 drummers and 14 styles, then shape each section (verse, chorus, bridge) with an XY pad and a few sliders.
- It runs as a VST3/CLAP plug-in that follows your DAW's tempo, or it exports MIDI files you can drop into any DAW.
- A real recorded drum kit is built in. There's nothing else to install.
- It runs on Mac (Intel and Apple Silicon), Windows and Linux.

I built it with an AI coding assistant (Claude). The ideas, the drummer personalities and the testing are mine. Claude wrote most of the code.

Download and source: https://github.com/liamhiggins2011/session-drummer/releases/latest

Feedback on the grooves would help most. Is the playing too busy, too stiff, or about right?

---

## r/vibecoding

**Title:** Vibe-coded a full audio plug-in: a virtual drummer that runs in any DAW, on Mac, Windows and Linux

I wanted a drummer like the one built into Logic for other DAWs, so I built it with Claude Code over a couple of days.

It ended up as a Rust app plus VST3 and CLAP plug-ins, with a real sampled drum kit compiled in. Claude cross-compiled the Windows and Mac versions from Linux, so one machine builds all three.

Things that surprised me:
- Plug-in formats are a mess. Some DAWs load only effects, some Flatpak DAWs need an older glibc, and the Mac build has to be signed before Apple Silicon will run it. Every one of those turned up as a bug and got fixed.
- Getting it to sound human was the hard part. Ghost notes, pushing and pulling the beat, and changing a bar here and there made more difference than the samples did.

Free/open source: https://github.com/liamhiggins2011/session-drummer/releases/latest

---

## r/linuxaudio

**Title:** Session Drummer: free virtual drummer, native Linux VST3 + CLAP + standalone (with live ALSA MIDI out)

I wanted a virtual session drummer that runs natively on Linux, so I built one.

- VST3 and CLAP plug-ins that follow host tempo and transport and output audio plus GM drum MIDI on channel 10.
- A standalone app with a virtual ALSA MIDI port ("Session Drummer Out") for driving Hydrogen, DrumGizmo or any sampler.
- The plug-ins are built against an older glibc so Flatpak hosts can load them. If your Flatpak DAW shows a blank plug-in window on Wayland, give it X11 access with `flatpak override --user --nosocket=fallback-x11 --socket=x11 <app-id>`.
- A Salamander Drumkit subset (CC BY-SA) is built in. You can also point it at any folder of WAV/FLAC hits.
- There's also an FX version for hosts that only take effects.
- No LV2 yet, because the framework (nih-plug) doesn't support it.

Disclosure: I wrote it with Claude (an AI coding assistant). It's GPL, so the source is all there to check: https://github.com/liamhiggins2011/session-drummer/releases/latest

I've tested it most on Fedora. Reports from Reaper, Ardour and Bitwig users would help.

---

## Where to post, and where not to

Post (AI-built projects are welcome or neutral):
- r/ClaudeAI: projects built with Claude are the point of the sub. Use the "Built with Claude" flair.
- r/vibecoding: AI-built projects are the topic.
- r/SideProject: built for sharing projects.
- r/linuxaudio: small and friendly to free Linux plug-ins. Read the sidebar first and keep the disclosure line.

Check the rules first, and use the weekly self-promo thread if the sub has one:
- r/Reaper and r/Bitwig: free plug-ins sometimes do fine there, but check whether they allow self-promotion.
- r/edmproduction: reportedly neutral on AI, but self-promotion is limited to its daily/weekly threads.

Don't post:
- r/opensource: since October 24, 2026 it bans projects made with AI, and violators can be permanently banned. It also requires projects to be at least a year old with multiple contributors.
- r/WeAreTheMusicMakers: its rules reportedly say "If you post anything AI related you will be banned."
- r/ableton: reportedly has a "No AI" rule and bans self-promotion. Let your friend mention it there if they like it, rather than posting it yourself.
- r/audioengineering: no self-promotion.

Space the posts out (one or two a day) instead of posting everywhere at once. Reddit's spam filter flags the same link posted to many subs in a short time.
