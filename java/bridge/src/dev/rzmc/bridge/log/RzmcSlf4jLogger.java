package dev.rzmc.bridge.log;

import org.slf4j.Marker;
import org.slf4j.event.Level;
import org.slf4j.helpers.LegacyAbstractLogger;
import org.slf4j.helpers.MessageFormatter;

public final class RzmcSlf4jLogger extends LegacyAbstractLogger {
    RzmcSlf4jLogger(String name) {
        this.name = name;
    }

    @Override
    public boolean isTraceEnabled() {
        return false;
    }

    @Override
    public boolean isDebugEnabled() {
        return false;
    }

    @Override
    public boolean isInfoEnabled() {
        return true;
    }

    @Override
    public boolean isWarnEnabled() {
        return true;
    }

    @Override
    public boolean isErrorEnabled() {
        return true;
    }

    @Override
    protected String getFullyQualifiedCallerName() {
        return null;
    }

    @Override
    protected void handleNormalizedLoggingCall(Level level, Marker marker, String template, Object[] arguments, Throwable throwable) {
        int v = switch (level) {
            case ERROR -> 4;
            case WARN -> 3;
            case INFO -> 2;
            case DEBUG -> 1;
            case TRACE -> 0;
        };
        if (v < 2) {
            return;
        }
        RzmcLog4j.publish(v, name, MessageFormatter.arrayFormat(template, arguments).getMessage(), throwable);
    }
}
