import assert from "node:assert/strict";
import test from "node:test";

import {
  appendMacImeRawKey,
  macImeRawKey,
  resolveMacImeCompositionCommit,
  shouldSuppressImeCompositionKey,
} from "../src/modules/workspace/connections/terminal/imeInput.ts";

const printableKey = (key: string) => ({
  altKey: false,
  ctrlKey: false,
  isComposing: true,
  key,
  metaKey: false,
  type: "keydown",
});

test("macOS composing keydowns are kept out of xterm key handling", () => {
  assert.equal(
    shouldSuppressImeCompositionKey(
      printableKey("n"),
      false,
      "macos",
    ),
    true,
  );
  assert.equal(
    shouldSuppressImeCompositionKey(
      { ...printableKey("n"), isComposing: false },
      true,
      "macos",
    ),
    true,
  );
});

test("Linux WebKitGTK composing keydowns are kept out of xterm key handling", () => {
  // Regression (#831): on Fedora Wayland the composition was sent twice
  // ("lsi" became "lssisi") because only macOS suppressed composing
  // keydowns; WebKitGTK reports real keyCodes instead of Chromium's 229.
  assert.equal(
    shouldSuppressImeCompositionKey(
      printableKey("s"),
      false,
      "linux",
    ),
    true,
  );
  assert.equal(
    shouldSuppressImeCompositionKey(
      { ...printableKey("s"), isComposing: false },
      true,
      "linux",
    ),
    true,
  );
});

test("the IME workaround leaves non-composing keys and Windows unchanged", () => {
  assert.equal(
    shouldSuppressImeCompositionKey(
      { ...printableKey("n"), type: "keyup" },
      true,
      "macos",
    ),
    false,
  );
  assert.equal(
    shouldSuppressImeCompositionKey(
      { ...printableKey("n"), type: "keyup" },
      true,
      "linux",
    ),
    false,
  );
  assert.equal(
    shouldSuppressImeCompositionKey(
      printableKey("n"),
      true,
      "windows",
    ),
    false,
  );
  assert.equal(
    shouldSuppressImeCompositionKey(
      { ...printableKey("n"), isComposing: false },
      false,
      "macos",
    ),
    false,
  );
  assert.equal(
    shouldSuppressImeCompositionKey(
      { ...printableKey("n"), isComposing: false },
      false,
      "linux",
    ),
    false,
  );
});

test("macOS composition input records unmodified printable keys", () => {
  assert.equal(macImeRawKey(printableKey("n"), true), "n");
  assert.equal(appendMacImeRawKey("niha", printableKey("o"), true, true), "nihao");
  assert.equal(
    appendMacImeRawKey("ni", { ...printableKey("h"), metaKey: true }, true, true),
    "ni",
  );
  assert.equal(appendMacImeRawKey("ni", printableKey("h"), false, true), "ni");
  assert.equal(appendMacImeRawKey("ni", printableKey("h"), true, false), "ni");
});

test("macOS composition commits remove only IME-inserted whitespace", () => {
  assert.equal(resolveMacImeCompositionCommit("ni hao", "ni hao", "nihao"), "nihao");
  assert.equal(resolveMacImeCompositionCommit("ni hao", "ni hao", "ni hao"), "ni hao");
  assert.equal(resolveMacImeCompositionCommit("stale text", "你好", "nihao"), "你好");
  assert.equal(resolveMacImeCompositionCommit("Hello", "Hello", "hello"), "Hello");
  assert.equal(resolveMacImeCompositionCommit("stale text", ""), "");
  assert.equal(resolveMacImeCompositionCommit("fallback text"), "fallback text");
});
