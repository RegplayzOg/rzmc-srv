package dev.rzmc.bridge;

import java.io.File;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import org.apache.maven.repository.internal.MavenRepositorySystemUtils;
import org.eclipse.aether.DefaultRepositorySystemSession;
import org.eclipse.aether.RepositorySystem;
import org.eclipse.aether.artifact.DefaultArtifact;
import org.eclipse.aether.collection.CollectRequest;
import org.eclipse.aether.connector.basic.BasicRepositoryConnectorFactory;
import org.eclipse.aether.graph.Dependency;
import org.eclipse.aether.impl.DefaultServiceLocator;
import org.eclipse.aether.repository.LocalRepository;
import org.eclipse.aether.repository.RemoteRepository;
import org.eclipse.aether.resolution.ArtifactResult;
import org.eclipse.aether.resolution.DependencyRequest;
import org.eclipse.aether.resolution.DependencyResult;
import org.eclipse.aether.spi.connector.RepositoryConnectorFactory;
import org.eclipse.aether.spi.connector.transport.TransporterFactory;
import org.eclipse.aether.transport.http.HttpTransporterFactory;

final class Libraries {
    private static final String CENTRAL = System.getenv().getOrDefault("RZMC_MAVEN_MIRROR", "https://repo.maven.apache.org/maven2/");

    private final File folder;

    Libraries(File folder) {
        this.folder = folder;
    }

    @SuppressWarnings("deprecation")
    List<Path> resolve(List<String> coordinates, java.util.function.Consumer<String> log) {
        List<Path> out = new ArrayList<>();
        try {
            DefaultServiceLocator locator = MavenRepositorySystemUtils.newServiceLocator();
            locator.addService(RepositoryConnectorFactory.class, BasicRepositoryConnectorFactory.class);
            locator.addService(TransporterFactory.class, HttpTransporterFactory.class);
            RepositorySystem system = locator.getService(RepositorySystem.class);
            DefaultRepositorySystemSession session = MavenRepositorySystemUtils.newSession();
            session.setSystemProperties(System.getProperties());
            session.setLocalRepositoryManager(system.newLocalRepositoryManager(session, new LocalRepository(folder)));
            session.setReadOnly();
            List<RemoteRepository> repositories = system.newResolutionRepositories(session, List.of(new RemoteRepository.Builder("central", "default", CENTRAL).build()));
            List<Dependency> dependencies = new ArrayList<>();
            for (String c : coordinates) {
                dependencies.add(new Dependency(new DefaultArtifact(c), null));
            }
            DependencyResult result = system.resolveDependencies(session, new DependencyRequest(new CollectRequest((Dependency) null, dependencies, repositories), null));
            for (ArtifactResult artifact : result.getArtifactResults()) {
                Path jar = artifact.getArtifact().getFile().toPath();
                out.add(jar);
                log.accept("Loaded library " + jar.toAbsolutePath());
            }
        } catch (Exception e) {
            log.accept("Failed to resolve libraries " + coordinates + ": " + e);
        }
        return out;
    }
}
