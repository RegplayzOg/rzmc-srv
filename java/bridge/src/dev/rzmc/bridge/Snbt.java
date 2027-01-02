package dev.rzmc.bridge;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

public final class Snbt {
    private final String s;
    private int p;

    private Snbt(String s) {
        this.s = s;
    }

    public static Object parse(String text) {
        Snbt n = new Snbt(text);
        n.ws();
        return n.value();
    }

    @SuppressWarnings("unchecked")
    public static Map<String, Object> compound(String text) {
        if (text == null || text.isBlank()) {
            return new LinkedHashMap<>();
        }
        try {
            Object v = parse(text);
            return v instanceof Map ? (Map<String, Object>) v : new LinkedHashMap<>();
        } catch (RuntimeException e) {
            return new LinkedHashMap<>();
        }
    }

    private void ws() {
        while (p < s.length() && Character.isWhitespace(s.charAt(p))) {
            p++;
        }
    }

    private Object value() {
        char c = s.charAt(p);
        if (c == '{') {
            return map();
        }
        if (c == '[') {
            return list();
        }
        if (c == '"' || c == '\'') {
            return quoted();
        }
        int st = p;
        while (p < s.length() && ",]}: \t\r\n".indexOf(s.charAt(p)) < 0) {
            p++;
        }
        return scalar(s.substring(st, p));
    }

    private Object scalar(String t) {
        if (t.equals("true")) {
            return (byte) 1;
        }
        if (t.equals("false")) {
            return (byte) 0;
        }
        char l = t.isEmpty() ? ' ' : t.charAt(t.length() - 1);
        String body = t.isEmpty() ? t : t.substring(0, t.length() - 1);
        try {
            switch (l) {
                case 'b':
                case 'B':
                    return Byte.parseByte(body);
                case 's':
                case 'S':
                    return Short.parseShort(body);
                case 'l':
                case 'L':
                    return Long.parseLong(body);
                case 'f':
                case 'F':
                    return Float.parseFloat(body);
                case 'd':
                case 'D':
                    return Double.parseDouble(body);
                default:
                    break;
            }
            if (t.indexOf('.') >= 0) {
                return Double.parseDouble(t);
            }
            return Integer.parseInt(t);
        } catch (NumberFormatException e) {
            return t;
        }
    }

    private String quoted() {
        char q = s.charAt(p++);
        StringBuilder sb = new StringBuilder();
        while (p < s.length()) {
            char c = s.charAt(p++);
            if (c == '\\' && p < s.length()) {
                char n = s.charAt(p++);
                switch (n) {
                    case 'n' -> sb.append('\n');
                    case 't' -> sb.append('\t');
                    case 'r' -> sb.append('\r');
                    case 'u' -> {
                        sb.append((char) Integer.parseInt(s.substring(p, p + 4), 16));
                        p += 4;
                    }
                    default -> sb.append(n);
                }
            } else if (c == q) {
                break;
            } else {
                sb.append(c);
            }
        }
        return sb.toString();
    }

    private Map<String, Object> map() {
        Map<String, Object> m = new LinkedHashMap<>();
        p++;
        ws();
        while (s.charAt(p) != '}') {
            String k;
            if (s.charAt(p) == '"' || s.charAt(p) == '\'') {
                k = quoted();
            } else {
                int st = p;
                while (s.charAt(p) != ':') {
                    p++;
                }
                k = s.substring(st, p).trim();
            }
            ws();
            p++;
            ws();
            m.put(k, value());
            ws();
            if (s.charAt(p) == ',') {
                p++;
                ws();
            }
        }
        p++;
        return m;
    }

    private Object list() {
        p++;
        ws();
        char t = 0;
        if (p + 1 < s.length() && s.charAt(p + 1) == ';' && "BIL".indexOf(s.charAt(p)) >= 0) {
            t = s.charAt(p);
            p += 2;
            ws();
        }
        List<Object> out = new ArrayList<>();
        while (s.charAt(p) != ']') {
            out.add(value());
            ws();
            if (s.charAt(p) == ',') {
                p++;
                ws();
            }
        }
        p++;
        if (t == 0) {
            return out;
        }
        int n = out.size();
        if (t == 'B') {
            byte[] a = new byte[n];
            for (int i = 0; i < n; i++) {
                a[i] = ((Number) out.get(i)).byteValue();
            }
            return a;
        }
        if (t == 'I') {
            int[] a = new int[n];
            for (int i = 0; i < n; i++) {
                a[i] = ((Number) out.get(i)).intValue();
            }
            return a;
        }
        long[] a = new long[n];
        for (int i = 0; i < n; i++) {
            a[i] = ((Number) out.get(i)).longValue();
        }
        return a;
    }

    public static String write(Object v) {
        StringBuilder sb = new StringBuilder();
        write(sb, v);
        return sb.toString();
    }

    @SuppressWarnings("unchecked")
    private static void write(StringBuilder sb, Object v) {
        if (v instanceof Map<?, ?> m) {
            sb.append('{');
            boolean first = true;
            for (Map.Entry<String, Object> e : ((Map<String, Object>) m).entrySet()) {
                if (!first) {
                    sb.append(',');
                }
                first = false;
                str(sb, e.getKey());
                sb.append(':');
                write(sb, e.getValue());
            }
            sb.append('}');
        } else if (v instanceof List<?> l) {
            sb.append('[');
            for (int i = 0; i < l.size(); i++) {
                if (i > 0) {
                    sb.append(',');
                }
                write(sb, l.get(i));
            }
            sb.append(']');
        } else if (v instanceof byte[] a) {
            sb.append("[B;");
            for (int i = 0; i < a.length; i++) {
                sb.append(i > 0 ? "," : "").append(a[i]).append('b');
            }
            sb.append(']');
        } else if (v instanceof int[] a) {
            sb.append("[I;");
            for (int i = 0; i < a.length; i++) {
                sb.append(i > 0 ? "," : "").append(a[i]);
            }
            sb.append(']');
        } else if (v instanceof long[] a) {
            sb.append("[L;");
            for (int i = 0; i < a.length; i++) {
                sb.append(i > 0 ? "," : "").append(a[i]).append('L');
            }
            sb.append(']');
        } else if (v instanceof Byte b) {
            sb.append(b).append('b');
        } else if (v instanceof Short sh) {
            sb.append(sh).append('s');
        } else if (v instanceof Integer i) {
            sb.append(i);
        } else if (v instanceof Long l) {
            sb.append(l).append('L');
        } else if (v instanceof Float f) {
            sb.append(f).append('f');
        } else if (v instanceof Double d) {
            sb.append(d).append('d');
        } else if (v instanceof Boolean b) {
            sb.append(b ? "1b" : "0b");
        } else {
            str(sb, String.valueOf(v));
        }
    }

    private static void str(StringBuilder sb, String t) {
        sb.append('"');
        for (int i = 0; i < t.length(); i++) {
            char c = t.charAt(i);
            if (c == '"' || c == '\\') {
                sb.append('\\').append(c);
            } else if (c == '\n') {
                sb.append("\\n");
            } else if (c < 0x20) {
                sb.append(String.format("\\u%04x", (int) c));
            } else {
                sb.append(c);
            }
        }
        sb.append('"');
    }
}
