package cl.zkage.app

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class AppLockTest {
    @Test
    fun startsLocked() = assertTrue(AppLock().locked)

    @Test
    fun unlockOpensIt() {
        val lock = AppLock()
        lock.unlocked()
        assertFalse(lock.locked)
    }

    @Test
    fun aShortTripOutsideKeepsItOpen() {
        // The QR scanner, the NFC settings or a permission dialog take the app out briefly.
        val lock = AppLock(graceMillis = 60_000)
        lock.unlocked()
        lock.left(now = 1_000)
        lock.returned(now = 50_000)
        assertFalse(lock.locked)
    }

    @Test
    fun aLongAbsenceLocksIt() {
        val lock = AppLock(graceMillis = 60_000)
        lock.unlocked()
        lock.left(now = 1_000)
        lock.returned(now = 61_001)
        assertTrue(lock.locked)
    }

    @Test
    fun returningWithoutLeavingChangesNothing() {
        val lock = AppLock()
        lock.unlocked()
        lock.returned(now = 10_000_000)
        assertFalse(lock.locked)
    }

    @Test
    fun aClockGoingBackwardsLocks() {
        // A changed clock must not open the app for longer than the grace.
        val lock = AppLock(graceMillis = 60_000)
        lock.unlocked()
        lock.left(now = 100_000)
        lock.returned(now = 10_000)
        assertTrue(lock.locked)
    }

    @Test
    fun leavingWhileLockedStaysLocked() {
        val lock = AppLock()
        lock.left(now = 0)
        lock.returned(now = 1)
        assertTrue(lock.locked)
    }
}
