import { webview } from '@kit.ArkWeb';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { common } from '@kit.AbilityKit';
import { ProxyService } from '../proxy/ProxyService';

const DOMAIN = 0x0000;
const TAG = 'InputProxyIndex';
const APP_ORIGIN = 'https://app.inputproxy.local/';

class OhosJsBridge {
  private service: ProxyService;
  private controller: webview.WebviewController;

  constructor(service: ProxyService, controller: webview.WebviewController) {
    this.service = service;
    this.controller = controller;
  }

  public invoke(callId: string, cmd: string, argsJson: string): void {
    this.service.handleCommand(cmd, argsJson)
      .then((resultJson: string) => {
        this.resolveWeb(callId, true, resultJson);
      })
      .catch((err: Error) => {
        const msg = err && err.message ? err.message : String(err);
        this.resolveWeb(callId, false, JSON.stringify(msg));
      });
  }

  private resolveWeb(callId: string, ok: boolean, payloadJson: string): void {
    const js = `window.__INPUT_PROXY_OHOS_RESOLVE__ && window.__INPUT_PROXY_OHOS_RESOLVE__(${JSON.stringify(callId)}, ${ok ? 'true' : 'false'}, ${JSON.stringify(payloadJson)})`;
    try {
      this.controller.runJavaScript(js).catch((err: Error) => {
        hilog.debug(DOMAIN, TAG, 'runJavaScript callback failed: %{public}s', String(err));
      });
    } catch (err) {
      hilog.debug(DOMAIN, TAG, 'runJavaScript threw: %{public}s', String(err));
    }
  }
}

function guessMimeType(path: string): string {
  const lower = path.toLowerCase();
  if (lower.endsWith('.html')) {
    return 'text/html';
  }
  if (lower.endsWith('.js') || lower.endsWith('.mjs')) {
    return 'application/javascript';
  }
  if (lower.endsWith('.css')) {
    return 'text/css';
  }
  if (lower.endsWith('.json')) {
    return 'application/json';
  }
  if (lower.endsWith('.png')) {
    return 'image/png';
  }
  if (lower.endsWith('.jpg') || lower.endsWith('.jpeg')) {
    return 'image/jpeg';
  }
  if (lower.endsWith('.svg')) {
    return 'image/svg+xml';
  }
  if (lower.endsWith('.ico')) {
    return 'image/x-icon';
  }
  if (lower.endsWith('.woff2')) {
    return 'font/woff2';
  }
  return 'application/octet-stream';
}

@Entry
@Component
struct Index {
  private controller: webview.WebviewController = new webview.WebviewController();
  private service: ProxyService = new ProxyService();
  private bridge: OhosJsBridge = new OhosJsBridge(this.service, this.controller);

  aboutToAppear(): void {
    this.service.start();
  }

  onPageShow(): void {
    this.service.onForeground();
    this.notifyWebVisibility(false);
  }

  onPageHide(): void {
    this.service.onBackground();
    this.notifyWebVisibility(true);
  }

  private notifyWebVisibility(hidden: boolean): void {
    const js = `window.__INPUT_PROXY_NATIVE_VISIBILITY__ && window.__INPUT_PROXY_NATIVE_VISIBILITY__(${hidden ? 'true' : 'false'})`;
    try {
      this.controller.runJavaScript(js).catch((err: Error) => {
        hilog.debug(DOMAIN, TAG, 'notifyWebVisibility failed: %{public}s', String(err));
      });
    } catch (err) {
      hilog.debug(DOMAIN, TAG, 'notifyWebVisibility threw: %{public}s', String(err));
    }
  }

  aboutToDisappear(): void {
    this.service.stop();
  }

  private serveLocalAsset(url: string): WebResourceResponse | null {
    if (!url.startsWith(APP_ORIGIN)) {
      return null;
    }

    let relPath = url.substring(APP_ORIGIN.length);
    const qIdx = relPath.indexOf('?');
    if (qIdx >= 0) {
      relPath = relPath.substring(0, qIdx);
    }
    const hIdx = relPath.indexOf('#');
    if (hIdx >= 0) {
      relPath = relPath.substring(0, hIdx);
    }
    if (relPath.length === 0 || relPath === '/') {
      relPath = 'index.html';
    } else if (relPath.startsWith('/')) {
      relPath = relPath.substring(1);
    }

    const rawPath = `web/${relPath}`;
    try {
      const ctx = this.getUIContext().getHostContext() as common.UIAbilityContext;
      const bytes = ctx.resourceManager.getRawFileContentSync(rawPath);
      const response = new WebResourceResponse();
      response.setResponseData(bytes.buffer);
      response.setResponseEncoding('utf-8');
      response.setResponseMimeType(guessMimeType(relPath));
      response.setResponseCode(200);
      response.setReasonMessage('OK');
      response.setResponseIsReady(true);
      response.setResponseHeader([
        { headerKey: 'Access-Control-Allow-Origin', headerValue: '*' }
      ]);
      return response;
    } catch (err) {
      hilog.error(DOMAIN, TAG, 'Missing rawfile %{public}s: %{public}s', rawPath, String(err));
      const notFound = new WebResourceResponse();
      notFound.setResponseData('Not Found');
      notFound.setResponseEncoding('utf-8');
      notFound.setResponseMimeType('text/plain');
      notFound.setResponseCode(404);
      notFound.setReasonMessage('Not Found');
      notFound.setResponseIsReady(true);
      return notFound;
    }
  }

  build() {
    Column() {
      Web({ src: `${APP_ORIGIN}index.html`, controller: this.controller })
        .width('100%')
        .height('100%')
        .domStorageAccess(true)
        .javaScriptAccess(true)
        .fileAccess(true)
        .mixedMode(MixedMode.All)
        .javaScriptProxy({
          object: this.bridge,
          name: '__INPUT_PROXY_OHOS__',
          methodList: ['invoke'],
          controller: this.controller
        })
        .onInterceptRequest((event) => {
          if (!event) {
            return null;
          }
          const reqUrl = event.request.getRequestUrl();
          return this.serveLocalAsset(reqUrl);
        })
        .onConsole((event) => {
          if (event) {
            hilog.info(
              DOMAIN,
              TAG,
              'WebConsole[%{public}d]: %{public}s',
              event.message.getMessageLevel(),
              event.message.getMessage()
            );
          }
          return false;
        })
        .onErrorReceive((event) => {
          if (event) {
            hilog.error(
              DOMAIN,
              TAG,
              'WebError: %{public}s -> %{public}s (%{public}d)',
              event.request.getRequestUrl(),
              event.error.getErrorInfo(),
              event.error.getErrorCode()
            );
          }
        })
        .backgroundColor('#0F172A')
    }
    .width('100%')
    .height('100%')
    .backgroundColor('#0F172A')
  }
}
