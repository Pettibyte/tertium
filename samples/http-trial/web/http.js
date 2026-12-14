// Fetch classifies the complete response, including time to read the body.
const SUCCESS = 3, TIMEOUT = 4, FAILED = 5;
export async function request(url, timeout, controller) {
    const timer = setTimeout(() => controller.abort('deadline'), timeout);
    try {
        const response = await fetch(url, { signal: controller.signal });
        return response.ok && await response.text() === 'ok' ? SUCCESS : FAILED;
    } catch {
        return controller.signal.reason === 'deadline' ? TIMEOUT : FAILED;
    } finally {
        clearTimeout(timer);
    }
}
