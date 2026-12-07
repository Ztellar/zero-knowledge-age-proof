# 0011 — The fingerprint to open the app

Date: 2026-12-07. Status: **accepted, implemented**, tried on the Galaxy S25 (Android 17) on 2026-12-07.

## Tried on the S25

Installed over the previous version, keeping the stored proof. On 2026-12-07:

| Case | Result |
| --- | --- |
| Opening the app | The system prompt shows by itself |
| Fingerprint | Opens the stored proof |
| Back on the prompt | The lock screen, with "Se canceló la autenticación" and the Desbloquear button |
| Desbloquear | Shows the prompt again |
| 10 s outside, then back | No prompt |
| 65 s outside, then back | The prompt shows by itself |

Not tried: the PIN fallback, a phone without a lock screen, and a proof running while locked.

## Context

The user asked on 2026-12-07 that the app ask for the fingerprint to enter ("que pida la
huella dactilar para entrar en la app").

Until now, anyone holding the unlocked phone could open the app and present the stored proof
to a verifier: the proof is bound to the phone's key ([0004](0004-prove-once-present-many.md)),
not to the person. The face match ([0007](0007-face-match.md)) only runs once, before
proving.

## Decision

- **When:** the app opens locked. It locks again when it comes back after more than
  **60 seconds** outside. Shorter trips (Google's QR scanner, the NFC settings, a permission
  dialog, turning the phone) do not ask again. The time is measured with
  `SystemClock.elapsedRealtime()`, and a clock going backwards locks.
- **How:** the system's `android.hardware.biometrics.BiometricPrompt`, available since
  API 28 (the app's `minSdk` is 29), so **no new dependency**. It asks for a strong
  biometric (`BIOMETRIC_STRONG`, the fingerprint on the S25) and accepts the phone's PIN,
  pattern or password as a fallback, so a failing sensor does not lock the person out of
  their proof.
- **No lock screen on the phone:** the app does not open; it explains how to set one up and
  opens the settings.
- **A phone whose biometric API does not answer at all:** the app opens. The lock cannot be
  enforced there and it should not cost the person their proof.
- The proof keeps running in `ProverService` while the app is locked.

Code: [`AppLock.kt`](../../android/app/src/main/kotlin/cl/zkage/app/AppLock.kt) (the logic,
with unit tests in `AppLockTest`) and `LockScreen` in
[`Screens.kt`](../../android/app/src/main/kotlin/cl/zkage/app/ui/Screens.kt).

## What it does not do

- **It does not protect the key cryptographically.** It is a gate in the app's interface:
  the ML-DSA key does not require authentication in the Keystore
  (`setUserAuthenticationRequired`). Doing that would bind each presentation to the
  fingerprint in hardware, but changing the key invalidates the stored proof, and the
  software key of phones before API 37 would only be protected through its AES wrapping
  key. Left for later, as its own decision.
- It does not hide the app's screen in the recent apps list.
- It does not prove to the verifier that the fingerprint was used.

## What would invalidate it

- People find the 60 seconds too short or too long when presenting at a counter.
- A verifier requires knowing that the holder authenticated: then the key must require
  authentication in the Keystore (above).
