package horizons.ranges.api;

/** What a shore is at its waterline (the coasts pass: surface.rs's shore strip). */
public enum Shore {
    NONE,
    /** A sand beach. */
    SAND,
    /** The arid coast's red sand. */
    RED_SAND,
    /** Shingle: gravel. */
    SHINGLE,
    /** A rocky shore: bare rock, boulders. */
    ROCK,
    /** A mangrove's or a marsh's mud. */
    MUD,
    /** A snowy shore. */
    SNOW,
    /** A cliff standing 8 or more over the water. */
    CLIFF
}
