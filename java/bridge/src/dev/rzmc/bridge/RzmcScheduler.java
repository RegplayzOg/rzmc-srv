package dev.rzmc.bridge;

import dev.rzmc.bridge.gen.GenBukkitScheduler;
import io.papermc.paper.threadedregions.scheduler.AsyncScheduler;
import io.papermc.paper.threadedregions.scheduler.GlobalRegionScheduler;
import io.papermc.paper.threadedregions.scheduler.RegionScheduler;
import io.papermc.paper.threadedregions.scheduler.ScheduledTask;
import java.util.ArrayList;
import java.util.List;
import java.util.PriorityQueue;
import java.util.concurrent.Callable;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.Executor;
import java.util.concurrent.Future;
import java.util.concurrent.ScheduledFuture;
import java.util.concurrent.ScheduledThreadPoolExecutor;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.function.Consumer;
import java.util.logging.Level;
import org.bukkit.Location;
import org.bukkit.World;
import org.bukkit.plugin.IllegalPluginAccessException;
import org.bukkit.plugin.Plugin;
import org.bukkit.scheduler.BukkitRunnable;
import org.bukkit.scheduler.BukkitTask;
import org.bukkit.scheduler.BukkitWorker;

public final class RzmcScheduler extends GenBukkitScheduler {
    private final AtomicInteger ids = new AtomicInteger(1);
    private final PriorityQueue<Task> queue = new PriorityQueue<>((a, b) -> a.nextRun != b.nextRun ? Long.compare(a.nextRun, b.nextRun) : Integer.compare(a.id, b.id));
    private final Object lock = new Object();
    private final List<Task> all = new ArrayList<>();
    private final ScheduledThreadPoolExecutor pool;
    private final ScheduledThreadPoolExecutor asyncPool;
    private volatile long currentTick;
    private final GlobalRegionScheduler global = new Global();
    private final AsyncScheduler async = new Async();
    private final RegionScheduler region = new Region();

    RzmcScheduler() {
        pool = new ScheduledThreadPoolExecutor(2, r -> {
            Thread t = new Thread(r, "Rzmc Async Task Handler");
            t.setDaemon(true);
            return t;
        });
        pool.setRemoveOnCancelPolicy(true);
        asyncPool = new ScheduledThreadPoolExecutor(2, r -> {
            Thread t = new Thread(r, "Rzmc Async Scheduler");
            t.setDaemon(true);
            return t;
        });
        asyncPool.setRemoveOnCancelPolicy(true);
    }

    public GlobalRegionScheduler global() {
        return global;
    }

    public AsyncScheduler async() {
        return async;
    }

    public RegionScheduler region() {
        return region;
    }

    public EntityHolder entity() {
        return new EntityHolder();
    }

    final class Task implements Runnable {
        final int id;
        final Plugin plugin;
        final boolean sync;
        final long period;
        final Consumer<Task> body;
        volatile long nextRun;
        volatile boolean cancelled;
        volatile boolean running;
        volatile boolean finished;
        volatile Thread runner;

        Task(Plugin plugin, boolean sync, long delay, long period, Consumer<Task> body) {
            this.id = ids.getAndIncrement();
            this.plugin = plugin;
            this.sync = sync;
            this.period = period;
            this.body = body;
            this.nextRun = currentTick + Math.max(delay, 0);
        }

        @Override
        public void run() {
            running = true;
            try {
                body.accept(this);
            } catch (Throwable t) {
                String name = plugin.getDescription().getFullName();
                plugin.getLogger().log(Level.WARNING, "Task #" + id + " for " + name + " generated an exception", t);
            } finally {
                running = false;
                if (period <= 0) {
                    finished = true;
                    synchronized (lock) {
                        all.remove(this);
                    }
                }
            }
        }

        final BukkitTask bukkitView = new BukkitView();
        final ScheduledTask scheduledView = new ScheduledView();

        void cancelTask() {
            cancelled = true;
            synchronized (lock) {
                queue.remove(this);
                all.remove(this);
            }
        }

        ScheduledTask.ExecutionState state() {
            if (cancelled) {
                return running ? ScheduledTask.ExecutionState.CANCELLED_RUNNING : ScheduledTask.ExecutionState.CANCELLED;
            }
            if (running) {
                return ScheduledTask.ExecutionState.RUNNING;
            }
            return finished ? ScheduledTask.ExecutionState.FINISHED : ScheduledTask.ExecutionState.IDLE;
        }

        final class BukkitView implements BukkitTask {
            public int getTaskId() { return id; }
            public Plugin getOwner() { return plugin; }
            public boolean isSync() { return sync; }
            public boolean isCancelled() { return cancelled; }
            public void cancel() { cancelTask(); }
        }

        final class ScheduledView implements ScheduledTask {
            public Plugin getOwningPlugin() { return plugin; }
            public boolean isRepeatingTask() { return period > 0; }
            public boolean isCancelled() { return cancelled; }
            public ScheduledTask.CancelledState cancel() {
                if (cancelled) {
                    return ScheduledTask.CancelledState.CANCELLED_ALREADY;
                }
                if (finished) {
                    return ScheduledTask.CancelledState.ALREADY_EXECUTED;
                }
                boolean wasRunning = running;
                cancelTask();
                return wasRunning ? ScheduledTask.CancelledState.NEXT_RUNS_CANCELLED : ScheduledTask.CancelledState.CANCELLED_BY_CALLER;
            }
            public ScheduledTask.ExecutionState getExecutionState() { return state(); }
        }
    }

    private Task submit(Plugin plugin, boolean sync, long delay, long period, Consumer<Task> body) {
        if (plugin == null) {
            throw new IllegalArgumentException("Plugin cannot be null");
        }
        if (!plugin.isEnabled()) {
            throw new IllegalPluginAccessException("Plugin attempted to register task while disabled");
        }
        Task t = new Task(plugin, sync, delay, period, body);
        synchronized (lock) {
            queue.add(t);
            all.add(t);
        }
        return t;
    }

    void tick(long tick) {
        currentTick = tick;
        while (true) {
            Task t;
            synchronized (lock) {
                t = queue.peek();
                if (t == null || t.nextRun > tick) {
                    return;
                }
                queue.poll();
            }
            if (t.cancelled) {
                continue;
            }
            if (t.sync) {
                t.run();
            } else {
                pool.execute(t);
            }
            if (t.period > 0 && !t.cancelled) {
                t.nextRun = tick + t.period;
                synchronized (lock) {
                    queue.add(t);
                }
            }
        }
    }

    void shutdown() {
        synchronized (lock) {
            queue.clear();
            all.clear();
        }
        pool.shutdownNow();
        asyncPool.shutdownNow();
    }

    private static Consumer<Task> of(Runnable r) {
        return t -> r.run();
    }

    @Override
    public int scheduleSyncDelayedTask(Plugin p, Runnable r, long d) {
        return submit(p, true, d, 0, of(r)).id;
    }

    @Override
    public int scheduleSyncDelayedTask(Plugin p, BukkitRunnable r, long d) {
        return scheduleSyncDelayedTask(p, (Runnable) r, d);
    }

    @Override
    public int scheduleSyncDelayedTask(Plugin p, Runnable r) {
        return submit(p, true, 0, 0, of(r)).id;
    }

    @Override
    public int scheduleSyncDelayedTask(Plugin p, BukkitRunnable r) {
        return scheduleSyncDelayedTask(p, (Runnable) r);
    }

    @Override
    public int scheduleSyncRepeatingTask(Plugin p, Runnable r, long d, long per) {
        return submit(p, true, d, per < 1 ? 1 : per, of(r)).id;
    }

    @Override
    public int scheduleSyncRepeatingTask(Plugin p, BukkitRunnable r, long d, long per) {
        return scheduleSyncRepeatingTask(p, (Runnable) r, d, per);
    }

    @Override
    public int scheduleAsyncDelayedTask(Plugin p, Runnable r, long d) {
        return submit(p, false, d, 0, of(r)).id;
    }

    @Override
    public int scheduleAsyncDelayedTask(Plugin p, Runnable r) {
        return submit(p, false, 0, 0, of(r)).id;
    }

    @Override
    public int scheduleAsyncRepeatingTask(Plugin p, Runnable r, long d, long per) {
        return submit(p, false, d, per < 1 ? 1 : per, of(r)).id;
    }

    @Override
    public <T> Future<T> callSyncMethod(Plugin p, Callable<T> c) {
        CompletableFuture<T> f = new CompletableFuture<>();
        submit(p, true, 0, 0, t -> {
            try {
                f.complete(c.call());
            } catch (Throwable e) {
                f.completeExceptionally(e);
            }
        });
        return f;
    }

    @Override
    public void cancelTask(int id) {
        Task found = null;
        synchronized (lock) {
            for (Task t : all) {
                if (t.id == id) {
                    found = t;
                    break;
                }
            }
        }
        if (found != null) {
            found.cancelTask();
        }
    }

    @Override
    public void cancelTasks(Plugin p) {
        List<Task> copy;
        synchronized (lock) {
            copy = new ArrayList<>(all);
        }
        for (Task t : copy) {
            if (t.plugin == p) {
                t.cancelTask();
            }
        }
    }

    @Override
    public boolean isCurrentlyRunning(int id) {
        synchronized (lock) {
            for (Task t : all) {
                if (t.id == id) {
                    return t.running;
                }
            }
        }
        return false;
    }

    @Override
    public boolean isQueued(int id) {
        synchronized (lock) {
            for (Task t : all) {
                if (t.id == id) {
                    return !t.cancelled;
                }
            }
        }
        return false;
    }

    @Override
    public List<BukkitWorker> getActiveWorkers() {
        return List.of();
    }

    @Override
    public List<BukkitTask> getPendingTasks() {
        synchronized (lock) {
            List<BukkitTask> out = new ArrayList<>();
            for (Task t : all) {
                out.add(t.bukkitView);
            }
            return out;
        }
    }

    @Override
    public BukkitTask runTask(Plugin p, Runnable r) {
        return submit(p, true, 0, 0, of(r)).bukkitView;
    }

    @Override
    public void runTask(Plugin p, Consumer<? super BukkitTask> c) {
        submit(p, true, 0, 0, t -> c.accept(t.bukkitView));
    }

    @Override
    public BukkitTask runTask(Plugin p, BukkitRunnable r) {
        return runTask(p, (Runnable) r);
    }

    @Override
    public BukkitTask runTaskAsynchronously(Plugin p, Runnable r) {
        return submit(p, false, 0, 0, of(r)).bukkitView;
    }

    @Override
    public void runTaskAsynchronously(Plugin p, Consumer<? super BukkitTask> c) {
        submit(p, false, 0, 0, t -> c.accept(t.bukkitView));
    }

    @Override
    public BukkitTask runTaskAsynchronously(Plugin p, BukkitRunnable r) {
        return runTaskAsynchronously(p, (Runnable) r);
    }

    @Override
    public BukkitTask runTaskLater(Plugin p, Runnable r, long d) {
        return submit(p, true, d, 0, of(r)).bukkitView;
    }

    @Override
    public void runTaskLater(Plugin p, Consumer<? super BukkitTask> c, long d) {
        submit(p, true, d, 0, t -> c.accept(t.bukkitView));
    }

    @Override
    public BukkitTask runTaskLater(Plugin p, BukkitRunnable r, long d) {
        return runTaskLater(p, (Runnable) r, d);
    }

    @Override
    public BukkitTask runTaskLaterAsynchronously(Plugin p, Runnable r, long d) {
        return submit(p, false, d, 0, of(r)).bukkitView;
    }

    @Override
    public void runTaskLaterAsynchronously(Plugin p, Consumer<? super BukkitTask> c, long d) {
        submit(p, false, d, 0, t -> c.accept(t.bukkitView));
    }

    @Override
    public BukkitTask runTaskLaterAsynchronously(Plugin p, BukkitRunnable r, long d) {
        return runTaskLaterAsynchronously(p, (Runnable) r, d);
    }

    @Override
    public BukkitTask runTaskTimer(Plugin p, Runnable r, long d, long per) {
        return submit(p, true, d, per < 1 ? 1 : per, of(r)).bukkitView;
    }

    @Override
    public void runTaskTimer(Plugin p, Consumer<? super BukkitTask> c, long d, long per) {
        submit(p, true, d, per < 1 ? 1 : per, t -> c.accept(t.bukkitView));
    }

    @Override
    public BukkitTask runTaskTimer(Plugin p, BukkitRunnable r, long d, long per) {
        return runTaskTimer(p, (Runnable) r, d, per);
    }

    @Override
    public BukkitTask runTaskTimerAsynchronously(Plugin p, Runnable r, long d, long per) {
        return submit(p, false, d, per < 1 ? 1 : per, of(r)).bukkitView;
    }

    @Override
    public void runTaskTimerAsynchronously(Plugin p, Consumer<? super BukkitTask> c, long d, long per) {
        submit(p, false, d, per < 1 ? 1 : per, t -> c.accept(t.bukkitView));
    }

    @Override
    public BukkitTask runTaskTimerAsynchronously(Plugin p, BukkitRunnable r, long d, long per) {
        return runTaskTimerAsynchronously(p, (Runnable) r, d, per);
    }

    @Override
    public Executor getMainThreadExecutor(Plugin p) {
        return r -> submit(p, true, 0, 0, of(r));
    }

    private final class Global implements GlobalRegionScheduler {
        @Override
        public void execute(Plugin p, Runnable r) {
            submit(p, true, 0, 0, of(r));
        }

        @Override
        public ScheduledTask run(Plugin p, Consumer<ScheduledTask> c) {
            return submit(p, true, 0, 0, t -> c.accept(t.scheduledView)).scheduledView;
        }

        @Override
        public ScheduledTask runDelayed(Plugin p, Consumer<ScheduledTask> c, long delay) {
            return submit(p, true, Math.max(delay, 1), 0, t -> c.accept(t.scheduledView)).scheduledView;
        }

        @Override
        public ScheduledTask runAtFixedRate(Plugin p, Consumer<ScheduledTask> c, long initial, long period) {
            return submit(p, true, Math.max(initial, 1), Math.max(period, 1), t -> c.accept(t.scheduledView)).scheduledView;
        }

        @Override
        public void cancelTasks(Plugin p) {
            RzmcScheduler.this.cancelTasks(p);
        }
    }

    private final class Region implements RegionScheduler {
        @Override
        public void execute(Plugin p, World w, int x, int z, Runnable r) {
            submit(p, true, 0, 0, of(r));
        }

        @Override
        public ScheduledTask run(Plugin p, World w, int x, int z, Consumer<ScheduledTask> c) {
            return submit(p, true, 0, 0, t -> c.accept(t.scheduledView)).scheduledView;
        }

        @Override
        public ScheduledTask runDelayed(Plugin p, World w, int x, int z, Consumer<ScheduledTask> c, long delay) {
            return submit(p, true, Math.max(delay, 1), 0, t -> c.accept(t.scheduledView)).scheduledView;
        }

        @Override
        public ScheduledTask runAtFixedRate(Plugin p, World w, int x, int z, Consumer<ScheduledTask> c, long initial, long period) {
            return submit(p, true, Math.max(initial, 1), Math.max(period, 1), t -> c.accept(t.scheduledView)).scheduledView;
        }
    }

    final class EntityHolder implements io.papermc.paper.threadedregions.scheduler.EntityScheduler {
        @Override
        public boolean execute(Plugin p, Runnable r, Runnable retired, long delay) {
            submit(p, true, Math.max(delay, 0), 0, of(r));
            return true;
        }

        @Override
        public ScheduledTask run(Plugin p, Consumer<ScheduledTask> c, Runnable retired) {
            return submit(p, true, 0, 0, t -> c.accept(t.scheduledView)).scheduledView;
        }

        @Override
        public ScheduledTask runDelayed(Plugin p, Consumer<ScheduledTask> c, Runnable retired, long delay) {
            return submit(p, true, Math.max(delay, 1), 0, t -> c.accept(t.scheduledView)).scheduledView;
        }

        @Override
        public ScheduledTask runAtFixedRate(Plugin p, Consumer<ScheduledTask> c, Runnable retired, long initial, long period) {
            return submit(p, true, Math.max(initial, 1), Math.max(period, 1), t -> c.accept(t.scheduledView)).scheduledView;
        }
    }

    private final class Async implements AsyncScheduler {
        private final List<Wrapped> live = new ArrayList<>();

        final class Wrapped implements ScheduledTask {
            final Plugin plugin;
            final boolean repeating;
            volatile ScheduledFuture<?> future;
            volatile boolean cancelled;
            volatile boolean running;
            volatile boolean done;

            Wrapped(Plugin plugin, boolean repeating) {
                this.plugin = plugin;
                this.repeating = repeating;
            }

            @Override
            public Plugin getOwningPlugin() {
                return plugin;
            }

            @Override
            public boolean isRepeatingTask() {
                return repeating;
            }

            @Override
            public ScheduledTask.CancelledState cancel() {
                if (cancelled) {
                    return ScheduledTask.CancelledState.CANCELLED_ALREADY;
                }
                if (done) {
                    return ScheduledTask.CancelledState.ALREADY_EXECUTED;
                }
                cancelled = true;
                ScheduledFuture<?> f = future;
                if (f != null) {
                    f.cancel(false);
                }
                synchronized (live) {
                    live.remove(this);
                }
                return running ? ScheduledTask.CancelledState.NEXT_RUNS_CANCELLED : ScheduledTask.CancelledState.CANCELLED_BY_CALLER;
            }

            @Override
            public ScheduledTask.ExecutionState getExecutionState() {
                if (cancelled) {
                    return running ? ScheduledTask.ExecutionState.CANCELLED_RUNNING : ScheduledTask.ExecutionState.CANCELLED;
                }
                if (running) {
                    return ScheduledTask.ExecutionState.RUNNING;
                }
                return done ? ScheduledTask.ExecutionState.FINISHED : ScheduledTask.ExecutionState.IDLE;
            }
        }

        private Wrapped schedule(Plugin p, Consumer<ScheduledTask> c, long delay, long period, TimeUnit unit) {
            Wrapped w = new Wrapped(p, period > 0);
            Runnable body = () -> {
                if (w.cancelled) {
                    return;
                }
                w.running = true;
                try {
                    c.accept(w);
                } catch (Throwable t) {
                    p.getLogger().log(Level.WARNING, "Async task for " + p.getDescription().getFullName() + " generated an exception", t);
                } finally {
                    w.running = false;
                    if (period <= 0) {
                        w.done = true;
                    }
                }
            };
            synchronized (live) {
                live.add(w);
            }
            w.future = period > 0 ? asyncPool.scheduleAtFixedRate(body, delay, period, unit) : asyncPool.schedule(body, delay, unit);
            return w;
        }

        @Override
        public ScheduledTask runNow(Plugin p, Consumer<ScheduledTask> c) {
            return schedule(p, c, 0, 0, TimeUnit.MILLISECONDS);
        }

        @Override
        public ScheduledTask runDelayed(Plugin p, Consumer<ScheduledTask> c, long delay, TimeUnit unit) {
            return schedule(p, c, delay, 0, unit);
        }

        @Override
        public ScheduledTask runAtFixedRate(Plugin p, Consumer<ScheduledTask> c, long initial, long period, TimeUnit unit) {
            return schedule(p, c, initial, Math.max(period, 1), unit);
        }

        @Override
        public void cancelTasks(Plugin p) {
            List<Wrapped> copy;
            synchronized (live) {
                copy = new ArrayList<>(live);
            }
            for (Wrapped w : copy) {
                if (w.plugin == p) {
                    w.cancel();
                }
            }
        }
    }
}
