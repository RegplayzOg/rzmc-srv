package dev.rzmc.bridge;

import dev.rzmc.bridge.log.RzmcLog4j;
import java.util.logging.Handler;
import java.util.logging.Level;
import java.util.logging.LogRecord;

public final class NativeHandler extends Handler {
    private final boolean prefixed;

    public NativeHandler(boolean prefixed) {
        this.prefixed = prefixed;
    }

    @Override
    public void publish(LogRecord record) {
        if (record == null) {
            return;
        }
        int v = record.getLevel().intValue();
        int level = v >= Level.SEVERE.intValue() ? 4 : v >= Level.WARNING.intValue() ? 3 : v >= Level.INFO.intValue() ? 2 : v >= Level.FINE.intValue() ? 1 : 0;
        if (level < 2) {
            return;
        }
        String msg = record.getMessage();
        if (msg != null && record.getParameters() != null && record.getParameters().length > 0) {
            try {
                msg = java.text.MessageFormat.format(msg, record.getParameters());
            } catch (IllegalArgumentException ignored) {
            }
        }
        RzmcLog4j.publish(level, "", msg == null ? "" : msg, record.getThrown());
    }

    @Override
    public void flush() {
    }

    @Override
    public void close() {
    }
}
