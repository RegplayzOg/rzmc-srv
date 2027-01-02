package dev.rzmc.bridge;

import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.atomic.LongAdder;

public final class Missing {
    private static final Map<String, LongAdder> HITS = new ConcurrentHashMap<>();

    private Missing() {
    }

    public static void hit(String what) {
        HITS.computeIfAbsent(what, k -> new LongAdder()).increment();
    }

    public static String report() {
        StringBuilder sb = new StringBuilder();
        HITS.entrySet().stream().sorted((a, b) -> Long.compare(b.getValue().sum(), a.getValue().sum())).forEach(e -> sb.append(e.getValue().sum()).append(' ').append(e.getKey()).append('\n'));
        return sb.toString();
    }

    public static void clear() {
        HITS.clear();
    }
}
