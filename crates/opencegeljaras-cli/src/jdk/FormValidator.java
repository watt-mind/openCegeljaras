// Single-file JDK helper for `opencegeljaras form validate --engine jdk`.
//
// Run as `java FormValidator.java MODE SOURCE ENTRY DOCUMENT` by the CLI only.
// MODE `mirror`: SOURCE is a verified `<host>/<path>` mirror directory and
// ENTRY the absolute path of the root schema inside it. MODE `jar`: SOURCE is
// a private copy of the pinned official jar and ENTRY the root schema's path
// inside it. Every schema location must resolve inside SOURCE; anything else
// fails the run, so nothing is ever fetched over the network.
//
// Protocol on standard error, one record per line, tab-separated:
//   version  <java.version>
//   finding  <line> <column> <key> <message>
//   result   conforming | nonconforming
//   failed   <reason>
// Exit 0 conforming, 3 nonconforming, 2 when no result was produced.

import java.io.InputStream;
import java.net.URI;
import java.nio.file.FileSystem;
import java.nio.file.FileSystems;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.HashMap;
import java.util.Map;
import javax.xml.XMLConstants;
import javax.xml.parsers.DocumentBuilderFactory;
import javax.xml.transform.stream.StreamSource;
import javax.xml.validation.Schema;
import javax.xml.validation.SchemaFactory;
import javax.xml.validation.Validator;
import org.w3c.dom.Element;
import org.w3c.dom.NodeList;
import org.w3c.dom.ls.LSInput;
import org.w3c.dom.ls.LSResourceResolver;
import org.xml.sax.ErrorHandler;
import org.xml.sax.SAXParseException;

public final class FormValidator {
    /** The official schema host prefix mapped into the jar's root. */
    private static final String OFFICIAL_PREFIX = "://schema.e-cegjegyzek.hu/schema/";
    /** The catalog inside the official jar. */
    private static final String CATALOG = "/cegnyomtatvany/catalog/catalog.xml";
    /** Findings kept; later ones are counted by the CLI as truncated. */
    private static final int MAX_FINDINGS = 257;

    private static final class Unresolved extends RuntimeException {
        Unresolved() {
            super("unresolved", null, false, false);
        }
    }

    private static void record(String... fields) {
        StringBuilder line = new StringBuilder();
        for (int i = 0; i < fields.length; i++) {
            if (i > 0) {
                line.append('\t');
            }
            line.append(fields[i].replace('\t', ' ').replace('\r', ' ').replace('\n', ' '));
        }
        System.err.println(line);
    }

    private static String key(String message) {
        int colon = message.indexOf(':');
        if (colon > 0 && message.substring(0, colon).matches("[A-Za-z0-9._-]{1,64}")) {
            return message.substring(0, colon);
        }
        return "unknown";
    }

    /** Whether `candidate` lies inside `root` after normalisation. */
    private static boolean inside(Path root, Path candidate) {
        return candidate.normalize().startsWith(root.normalize());
    }

    private static Map<String, Path> catalog(Path root) throws Exception {
        Map<String, Path> map = new HashMap<>();
        Path file = root.resolve(CATALOG.substring(1));
        if (!Files.isRegularFile(file)) {
            return map;
        }
        DocumentBuilderFactory factory = DocumentBuilderFactory.newInstance();
        factory.setNamespaceAware(true);
        factory.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
        factory.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
        factory.setExpandEntityReferences(false);
        try (InputStream in = Files.newInputStream(file)) {
            NodeList uris = factory.newDocumentBuilder().parse(in).getElementsByTagNameNS("*", "uri");
            for (int i = 0; i < uris.getLength(); i++) {
                Element entry = (Element) uris.item(i);
                String target = entry.getAttribute("uri");
                if (target.startsWith("/")) {
                    Path path = root.resolve(target.substring(1));
                    if (inside(root, path)) {
                        map.put(entry.getAttribute("name"), path);
                    }
                }
            }
        }
        return map;
    }

    /** Map one schema location to a path inside `root`, or null. */
    private static Path locate(String mode, Path root, Map<String, Path> catalog,
            String namespace, String system, String base) {
        Path found = null;
        if (system != null && system.contains("://")) {
            int scheme = system.indexOf("://");
            String rest = system.substring(scheme + 3);
            String protocol = system.substring(0, scheme);
            if (protocol.equals("http") || protocol.equals("https")) {
                if (mode.equals("mirror")) {
                    found = root.resolve(rest);
                } else if (system.substring(scheme).startsWith(OFFICIAL_PREFIX)) {
                    found = root.resolve(system.substring(scheme + OFFICIAL_PREFIX.length()));
                }
            }
        } else if (system != null && base != null) {
            try {
                Path parent = Path.of(new URI(base)).getParent();
                if (parent != null) {
                    found = parent.resolve(system);
                }
            } catch (Exception ignored) {
                found = null;
            }
        }
        if (found == null && namespace != null) {
            found = catalog.get(namespace);
        }
        if (found == null || !inside(root, found) || !Files.isRegularFile(found)) {
            return null;
        }
        return found.normalize();
    }

    public static void main(String[] args) {
        record("version", System.getProperty("java.version", "unknown"));
        if (args.length != 4 || !(args[0].equals("mirror") || args[0].equals("jar"))) {
            record("failed", "arguments");
            System.exit(2);
        }
        String mode = args[0];
        FileSystem jar = null;
        try {
            Path root;
            if (mode.equals("jar")) {
                jar = FileSystems.newFileSystem(Path.of(args[1]), (ClassLoader) null);
                root = jar.getPath("/");
            } else {
                root = Path.of(args[1]).toAbsolutePath().normalize();
            }
            Path entry = mode.equals("jar") ? root.resolve(args[2].replaceFirst("^/", "")) : Path.of(args[2]);
            if (!inside(root, entry) || !Files.isRegularFile(entry)) {
                record("failed", "entry");
                System.exit(2);
            }
            Map<String, Path> catalog = catalog(root);
            final Path schemaRoot = root;

            SchemaFactory factory = SchemaFactory.newInstance(XMLConstants.W3C_XML_SCHEMA_NS_URI);
            factory.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
            factory.setProperty(XMLConstants.ACCESS_EXTERNAL_DTD, "");
            factory.setProperty(XMLConstants.ACCESS_EXTERNAL_SCHEMA, "file,jar");
            LSResourceResolver resolver = (type, namespace, publicId, system, base) -> {
                Path path = locate(mode, schemaRoot, catalog, namespace, system, base);
                if (path == null) {
                    throw new Unresolved();
                }
                try {
                    LSInput input = new Input(path.toUri().toString(), Files.newInputStream(path));
                    return input;
                } catch (java.io.IOException error) {
                    throw new Unresolved();
                }
            };
            factory.setResourceResolver(resolver);
            factory.setErrorHandler(new ErrorHandler() {
                public void warning(SAXParseException e) throws SAXParseException {
                    throw e;
                }

                public void error(SAXParseException e) throws SAXParseException {
                    throw e;
                }

                public void fatalError(SAXParseException e) throws SAXParseException {
                    throw e;
                }
            });
            Schema schema;
            try (InputStream in = Files.newInputStream(entry)) {
                schema = factory.newSchema(new StreamSource(in, entry.toUri().toString()));
            } catch (Unresolved error) {
                record("failed", "unresolved_schema");
                System.exit(2);
                return;
            } catch (Exception error) {
                record("failed", "schema");
                System.exit(2);
                return;
            }

            Validator validator = schema.newValidator();
            validator.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
            validator.setProperty(XMLConstants.ACCESS_EXTERNAL_DTD, "");
            validator.setProperty(XMLConstants.ACCESS_EXTERNAL_SCHEMA, "");
            validator.setResourceResolver((type, namespace, publicId, system, base) -> {
                throw new Unresolved();
            });
            final int[] errors = {0};
            validator.setErrorHandler(new ErrorHandler() {
                private void finding(SAXParseException e) {
                    errors[0]++;
                    if (errors[0] <= MAX_FINDINGS) {
                        String message = e.getMessage() == null ? "" : e.getMessage();
                        record("finding", Integer.toString(e.getLineNumber()),
                                Integer.toString(e.getColumnNumber()), key(message), message);
                    }
                }

                public void warning(SAXParseException e) {
                }

                public void error(SAXParseException e) {
                    finding(e);
                }

                public void fatalError(SAXParseException e) {
                    finding(e);
                }
            });
            try (InputStream in = Files.newInputStream(Path.of(args[3]))) {
                validator.validate(new StreamSource(in, "document.xml"));
            } catch (SAXParseException error) {
                // Already reported through the handler.
            }
            record("result", errors[0] == 0 ? "conforming" : "nonconforming");
            System.exit(errors[0] == 0 ? 0 : 3);
        } catch (Unresolved error) {
            record("failed", "unresolved");
            System.exit(2);
        } catch (Exception error) {
            record("failed", "internal");
            System.exit(2);
        }
    }

    /** A minimal LSInput carrying one already-opened stream. */
    private static final class Input implements LSInput {
        private final String systemId;
        private InputStream stream;

        Input(String systemId, InputStream stream) {
            this.systemId = systemId;
            this.stream = stream;
        }

        public java.io.Reader getCharacterStream() { return null; }
        public void setCharacterStream(java.io.Reader characterStream) { }
        public InputStream getByteStream() { return stream; }
        public void setByteStream(InputStream byteStream) { stream = byteStream; }
        public String getStringData() { return null; }
        public void setStringData(String stringData) { }
        public String getSystemId() { return systemId; }
        public void setSystemId(String id) { }
        public String getPublicId() { return null; }
        public void setPublicId(String publicId) { }
        public String getBaseURI() { return null; }
        public void setBaseURI(String baseURI) { }
        public String getEncoding() { return null; }
        public void setEncoding(String encoding) { }
        public boolean getCertifiedText() { return false; }
        public void setCertifiedText(boolean certifiedText) { }
    }
}
