package dev.rzmc.bridge.log;

import dev.rzmc.bridge.Natives;
import java.io.PrintWriter;
import java.io.StringWriter;
import org.apache.logging.log4j.Level;
import org.apache.logging.log4j.LogManager;
import org.apache.logging.log4j.Marker;
import org.apache.logging.log4j.MarkerManager;
import org.apache.logging.log4j.core.LogEvent;
import org.apache.logging.log4j.core.Logger;
import org.apache.logging.log4j.core.appender.AbstractAppender;
import org.apache.logging.log4j.core.config.Property;

public final class RzmcLog4j {
    private static final String PRINTED = "RZMC_PRINTED";
    private static volatile boolean installed;
    private static volatile boolean failed;

    private RzmcLog4j() {
    }

    public static void install() {
        if (installed || failed) {
            return;
        }
        synchronized (RzmcLog4j.class) {
            if (installed || failed) {
                return;
            }
            try {
                System.setProperty("log4j2.contextSelector", "org.apache.logging.log4j.core.selector.BasicContextSelector");
                System.setProperty("log4j2.disable.jmx", "true");
                System.setProperty("log4j.shutdownHookEnabled", "false");
                Logger root = (Logger) LogManager.getRootLogger();
                Forwarder forwarder = new Forwarder();
                forwarder.start();
                root.addAppender(forwarder);
                installed = true;
            } catch (Throwable t) {
                failed = true;
                write(3, "log4j unavailable: " + t);
            }
        }
    }

    public static void publish(int level, String logger, String message, Throwable thrown) {
        install();
        if (!installed) {
            write(level, format(logger, message, thrown));
            return;
        }
        LogManager.getLogger(logger).log(level(level), (Object) message, thrown);
    }

    public static void printed(String message) {
        install();
        if (installed) {
            Marker marker = MarkerManager.getMarker(PRINTED);
            LogManager.getRootLogger().info(marker, (Object) message);
        }
    }

    private static Level level(int level) {
        return level >= 4 ? Level.ERROR : level == 3 ? Level.WARN : Level.INFO;
    }

    private static String format(String logger, String message, Throwable thrown) {
        StringBuilder sb = new StringBuilder();
        if (logger != null && !logger.isEmpty()) {
            sb.append('[').append(logger.substring(logger.lastIndexOf('.') + 1)).append("] ");
        }
        sb.append(message);
        if (thrown != null) {
            StringWriter w = new StringWriter();
            thrown.printStackTrace(new PrintWriter(w));
            sb.append('\n').append(w.toString().stripTrailing());
        }
        return sb.toString();
    }

    private static void write(int level, String text) {
        try {
            Natives.log(level, text);
        } catch (UnsatisfiedLinkError e) {
            System.err.println(text);
        }
    }

    private static final class Forwarder extends AbstractAppender {
        Forwarder() {
            super("rzmcConsole", null, null, true, Property.EMPTY_ARRAY);
        }

        @Override
        public void append(LogEvent event) {
            Marker marker = event.getMarker();
            if (marker != null && marker.isInstanceOf(PRINTED)) {
                return;
            }
            int level = event.getLevel().isMoreSpecificThan(Level.ERROR) ? 4 : event.getLevel().isMoreSpecificThan(Level.WARN) ? 3 : 2;
            write(level, format(event.getLoggerName(), event.getMessage().getFormattedMessage(), event.getThrown()));
        }
    }
}
