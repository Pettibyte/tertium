// Development host media policy: the standalone validation form loads no remote media.
// The compiler emits the app-specific policy instead of copying this file.
namespace WindowsHost;

internal static class GeneratedMedia
{
    // The standalone validation form uses no remote images.
    internal static readonly string[] Hosts = [];

    // The validation form does not accept arbitrary HTTPS media hosts.
    internal const bool AnyHttps = false;

    // The validation form does not disclose media hosts at runtime.
    internal const bool RuntimeDisclosure = false;
}