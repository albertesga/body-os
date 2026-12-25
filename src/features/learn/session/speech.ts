// English read aloud with a voice installed on the computer. Voices that need the network are
// ignored: the app never sends text out.
import { useEffect, useSyncExternalStore } from "react";

export function pickVoice(voices: readonly SpeechSynthesisVoice[]): SpeechSynthesisVoice | null {
  const local = voices.filter((v) => v.localService && /^en([-_]|$)/i.test(v.lang));
  return local.find((v) => /^en[-_]US/i.test(v.lang) && v.default) ?? local.find((v) => /^en[-_](US|GB)/i.test(v.lang)) ?? local[0] ?? null;
}

const synth = () => (typeof window !== "undefined" && "speechSynthesis" in window ? window.speechSynthesis : null);

const subscribe = (onChange: () => void) => {
  const s = synth();
  s?.addEventListener?.("voiceschanged", onChange);
  return () => s?.removeEventListener?.("voiceschanged", onChange);
};
const current = () => pickVoice(synth()?.getVoices() ?? [])?.voiceURI ?? null;
// Some systems only load their voices after the first time they are asked for.
current();

/** Whether the system can read English aloud without a connection. */
export const useCanSpeak = () => useSyncExternalStore(subscribe, current, () => null) !== null;

const RATE = { normal: 0.9, slow: 0.6 };

export function speak(text: string, pace: keyof typeof RATE = "normal") {
  const s = synth();
  const voice = pickVoice(s?.getVoices() ?? []);
  if (!s || !voice) return;
  s.cancel();
  const u = new SpeechSynthesisUtterance(text);
  u.voice = voice;
  u.lang = voice.lang;
  u.rate = RATE[pace];
  s.speak(u);
}

export const stopSpeaking = () => synth()?.cancel();

/** Silences the voice when the component goes away. */
export const useStopSpeaking = () => useEffect(() => stopSpeaking, []);
