import { describe, expect, it } from "vitest";
import { pickVoice } from "./speech";

const voice = (lang: string, localService: boolean, o: Partial<SpeechSynthesisVoice> = {}) => ({ lang, localService, default: false, name: lang, voiceURI: lang, ...o }) as SpeechSynthesisVoice;

describe("pickVoice", () => {
  it("never takes a voice that needs the network", () => {
    expect(pickVoice([voice("en-US", false), voice("es-ES", true)])).toBeNull();
  });
  it("prefers the American or British ones installed", () => {
    expect(pickVoice([voice("en-IN", true), voice("en-GB", true)])?.lang).toBe("en-GB");
    expect(pickVoice([voice("en-GB", true), voice("en-US", true, { default: true })])?.lang).toBe("en-US");
    expect(pickVoice([voice("en_AU", true)])?.lang).toBe("en_AU");
  });
});
