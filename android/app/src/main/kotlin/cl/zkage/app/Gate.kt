package cl.zkage.app

import cl.zkage.verifier.Mrz
import java.time.LocalDate

/** What Active Authentication said about the chip, from the most to the least broken. */
enum class ChipCheck {
    /** No DG15: the chip cannot prove it is original. */
    Missing,
    /** DG15 is not the one the SOD signs. */
    NotInSod,
    /** The chip did not answer, or its answer could not be checked. */
    NoAnswer,
    /** It answered, and the signature is wrong. */
    Invalid,
    /** A valid signature, but not ECDSA P-256 with SHA-256: the proof cannot check it. */
    NotProvable,
    Ok,
}

/** Why the proof cannot go on after reading the card; null in [Gate.check] means it can. */
sealed interface Blocker {
    /** The signatures do not hold: the data was altered or is not from the Registro Civil. */
    data object Altered : Blocker
    /** No known Chilean country key signed it (a new key the app lacks, or not Chilean). */
    data object UnknownIssuer : Blocker
    /** Decision 0009: a chip that cannot prove it is original stops here. */
    data object NotOriginal : Blocker
    data object Unsupported : Blocker
    /** The chip photo is missing, unreadable or not the one the SOD signs. */
    data object NoPhoto : Blocker
    data class Expired(val on: LocalDate) : Blocker
    data class Minor(val eligibleOn: LocalDate) : Blocker
}

object Gate {
    data class Input(
        val signaturesValid: Boolean,
        val issuerKnown: Boolean,
        val chip: ChipCheck,
        val photoValid: Boolean,
        val birth: LocalDate,
        val expiry: LocalDate,
    )

    /**
     * The order is the order of trust: nothing about age or expiry means anything until the
     * signatures and the chip hold.
     */
    fun check(
        input: Input,
        today: LocalDate,
        minAge: Int = 18,
    ): Blocker? = when {
        !input.signaturesValid -> Blocker.Altered
        !input.issuerKnown -> Blocker.UnknownIssuer
        input.chip == ChipCheck.NotProvable -> Blocker.Unsupported
        input.chip != ChipCheck.Ok -> Blocker.NotOriginal
        !input.photoValid -> Blocker.NoPhoto
        !input.expiry.isAfter(today) -> Blocker.Expired(input.expiry)
        !Mrz.isAtLeast(input.birth, today, minAge) -> Blocker.Minor(eligibleOn(input.birth, minAge))
        else -> null
    }

    /**
     * The first day [Mrz.isAtLeast] says yes. Someone born on 29 February turns a year older
     * on 1 March in a common year, as in the prover.
     */
    fun eligibleOn(birth: LocalDate, years: Int): LocalDate {
        val candidate = birth.plusYears(years.toLong())
        return if (Mrz.isAtLeast(birth, candidate, years)) candidate else candidate.plusDays(1)
    }
}
