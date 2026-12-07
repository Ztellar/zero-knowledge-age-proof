package cl.zkage.app

import android.app.Activity
import android.hardware.biometrics.BiometricManager
import android.hardware.biometrics.BiometricPrompt
import android.os.Build
import android.os.CancellationSignal

/**
 * Whether the app asks for the fingerprint before showing anything (decision 0011). Locked
 * when it opens, and again when it comes back after more than [graceMillis] outside: short
 * trips (the QR scanner, the NFC settings, a permission dialog) do not ask twice.
 *
 * Only the logic; [Biometric] shows the system's prompt.
 */
class AppLock(private val graceMillis: Long = 60_000) {
    var locked: Boolean = true
        private set

    private var leftAt: Long? = null

    fun unlocked() {
        locked = false
        leftAt = null
    }

    /** The app went to the background, at [now] (`SystemClock.elapsedRealtime()`). */
    fun left(now: Long) {
        if (!locked) leftAt = now
    }

    fun returned(now: Long) {
        val since = leftAt ?: return
        leftAt = null
        val away = now - since
        if (away < 0 || away > graceMillis) locked = true
    }
}

/**
 * The system's biometric prompt. Fingerprint (or another strong biometric) first, with the
 * phone's PIN, pattern or password as a fallback so a sensor that fails does not lock the
 * person out of their proof.
 */
object Biometric {
    enum class Availability { Ready, NoLockScreen, Unsupported }

    fun availability(activity: Activity): Availability {
        val manager = activity.getSystemService(BiometricManager::class.java) ?: return Availability.Unsupported
        val result = if (Build.VERSION.SDK_INT >= 30) {
            manager.canAuthenticate(BiometricManager.Authenticators.BIOMETRIC_STRONG or BiometricManager.Authenticators.DEVICE_CREDENTIAL)
        } else {
            @Suppress("DEPRECATION")
            manager.canAuthenticate()
        }
        return when (result) {
            BiometricManager.BIOMETRIC_SUCCESS -> Availability.Ready
            // On API 29 canAuthenticate() only looks at biometrics: with no fingerprint
            // enrolled, the PIN may still be there, and the prompt handles it.
            BiometricManager.BIOMETRIC_ERROR_NONE_ENROLLED ->
                if (Build.VERSION.SDK_INT < 30 && hasLockScreen(activity)) Availability.Ready else Availability.NoLockScreen
            BiometricManager.BIOMETRIC_ERROR_NO_HARDWARE, BiometricManager.BIOMETRIC_ERROR_HW_UNAVAILABLE ->
                if (hasLockScreen(activity)) Availability.Ready else Availability.NoLockScreen
            else -> Availability.Unsupported
        }
    }

    private fun hasLockScreen(activity: Activity) =
        activity.getSystemService(android.app.KeyguardManager::class.java)?.isDeviceSecure == true

    /** Calls [onSuccess] or [onError] on the main thread. Cancelling is an error too. */
    fun prompt(activity: Activity, onSuccess: () -> Unit, onError: (String) -> Unit) {
        val builder = BiometricPrompt.Builder(activity)
            .setTitle("Desbloquea Prueba de edad")
            .setSubtitle("Usa tu huella o el bloqueo de pantalla")
        if (Build.VERSION.SDK_INT >= 30) {
            builder.setAllowedAuthenticators(BiometricManager.Authenticators.BIOMETRIC_STRONG or BiometricManager.Authenticators.DEVICE_CREDENTIAL)
        } else {
            @Suppress("DEPRECATION")
            builder.setDeviceCredentialAllowed(true)
        }
        builder.build().authenticate(
            CancellationSignal(),
            activity.mainExecutor,
            object : BiometricPrompt.AuthenticationCallback() {
                override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) = onSuccess()

                override fun onAuthenticationError(errorCode: Int, errString: CharSequence) = onError(errString.toString())
            },
        )
    }
}
