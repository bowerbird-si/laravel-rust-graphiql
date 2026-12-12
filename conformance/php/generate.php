<?php

declare(strict_types=1);

/**
 * Generates conformance/fixtures/*.json from mll-lab/laravel-graphiql v4.2.0.
 *
 * Uses Orchestra Testbench to boot real Laravel applications in-process without
 * touching the network. Records factual observations about config defaults,
 * assets, routes, controller URL resolution, and rendered HTML structure.
 */

use Illuminate\Contracts\Console\Kernel as ConsoleKernel;
use Illuminate\Contracts\Http\Kernel as HttpKernel;
use Illuminate\Foundation\Application;
use Illuminate\Http\Request;
use Illuminate\Routing\Route;
use Illuminate\Support\ServiceProvider;
use MLL\GraphiQL\DownloadAssetsCommand;
use MLL\GraphiQL\GraphiQLAsset;
use MLL\GraphiQL\GraphiQLController;
use MLL\GraphiQL\GraphiQLServiceProvider;
use Orchestra\Testbench\Concerns\CreatesApplication;
use Symfony\Component\HttpKernel\Exception\NotFoundHttpException;

require __DIR__.'/vendor/autoload.php';

const APP_KEY = 'base64:AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8=';

/**
 * Lightweight Orchestra Testbench harness for booting isolated Laravel apps.
 */
final class AppFactory
{
    use CreatesApplication;

    /** @var callable(Application): void|null */
    private $beforeBoot;

    /** @var array<string, mixed> */
    private array $graphiqlConfig;

    private string $appEnv;

    private string $appUrl;

    /**
     * @param  array<string, mixed>  $graphiqlConfig
     * @param  callable(Application): void|null  $beforeBoot
     */
    public function __construct(
        array $graphiqlConfig = [],
        string $appEnv = 'testing',
        string $appUrl = 'http://localhost',
        ?callable $beforeBoot = null,
    ) {
        $this->graphiqlConfig = $graphiqlConfig;
        $this->appEnv = $appEnv;
        $this->appUrl = $appUrl;
        $this->beforeBoot = $beforeBoot;
    }

    /** @return list<class-string<ServiceProvider>> */
    protected function getPackageProviders($app): array
    {
        return [GraphiQLServiceProvider::class];
    }

    protected function getEnvironmentSetUp($app): void
    {
        $app['config']->set('app.key', APP_KEY);
        $app['config']->set('app.env', $this->appEnv);
        $app['config']->set('app.url', $this->appUrl);
        $app['config']->set('app.debug', false);

        foreach ($this->graphiqlConfig as $key => $value) {
            $app['config']->set("graphiql.{$key}", $value);
        }

        if ($this->beforeBoot !== null) {
            ($this->beforeBoot)($app);
        }
    }

    public function boot(): Application
    {
        $app = $this->createApplication();
        $app->make(HttpKernel::class);

        return $app;
    }
}

/**
 * Middleware that adds a marker header so fixtures can observe middleware execution.
 */
final class MarkerHeaderMiddleware
{
    public function handle(Request $request, Closure $next, string $value = 'applied'): mixed
    {
        $response = $next($request);
        $response->headers->set('X-GraphiQL-Test', $value);

        return $response;
    }
}

/**
 * Send a synthetic GET request through the Laravel HTTP kernel.
 *
 * @return array{status: int, content_type: ?string, body: string, headers: array<string, string>}
 */
function dispatchGet(Application $app, string $uri): array
{
    $kernel = $app->make(HttpKernel::class);
    $request = Request::create($uri, 'GET');
    $response = $kernel->handle($request);
    $kernel->terminate($request, $response);

    $headers = [];
    foreach (['content-type', 'x-graphiql-test'] as $headerName) {
        if ($response->headers->has($headerName)) {
            $headers[$headerName] = (string) $response->headers->get($headerName);
        }
    }
    ksort($headers);

    return [
        'status' => $response->getStatusCode(),
        'content_type' => $response->headers->get('content-type'),
        'body' => (string) $response->getContent(),
        'headers' => $headers,
    ];
}

/**
 * Extract structured facts from a rendered GraphiQL HTML page without storing
 * raw upstream template markup.
 *
 * @return array<string, mixed>
 */
function extractHtmlFacts(string $html): array
{
    $head = '';
    if (preg_match('/<head>(.*?)<\/head>/is', $html, $m)) {
        $head = $m[1];
    }
    $body = '';
    if (preg_match('/<body>(.*?)<\/body>/is', $html, $m)) {
        $body = $m[1];
    }

    $title = null;
    if (preg_match('/<title>(.*?)<\/title>/is', $head, $m)) {
        $title = $m[1];
    }

    $htmlLang = null;
    if (preg_match('/<html\s+lang="([^"]+)"/i', $html, $m)) {
        $htmlLang = $m[1];
    }

    $charset = null;
    if (preg_match('/<meta\s+charset="([^"]+)"/i', $head, $m)) {
        $charset = $m[1];
    }

    $viewport = null;
    if (preg_match('/<meta\s+name="viewport"\s+content="([^"]+)"/i', $head, $m)) {
        $viewport = $m[1];
    }

    preg_match_all('/<script\s+src="([^"]+)"[^>]*><\/script>/i', $head, $headScriptMatches);
    preg_match_all('/<link\s+rel="stylesheet"\s+href="([^"]+)"[^>]*\/?>/i', $head, $stylesheetMatches);
    $favicon = null;
    if (preg_match('/<link\s+rel="shortcut icon"\s+href="([^"]+)"[^>]*\/?>/i', $head, $m)) {
        $favicon = $m[1];
    }
    preg_match_all('/<script\s+src="([^"]+)"[^>]*><\/script>/i', $body, $bodyScriptMatches);

    $loadingText = null;
    if (preg_match('/<div\s+id="graphiql-loading">(.*?)<\/div>/is', $body, $m)) {
        $loadingText = $m[1];
    }

    $inlineScript = null;
    if (preg_match('/<script>(.*?)<\/script>/is', $body, $m)) {
        $inlineScript = trim($m[1]);
    }

    $fetcherUrl = null;
    $fetcherSubUrl = null;
    if ($inlineScript !== null) {
        if (preg_match("/url:\s*'([^']*)'/", $inlineScript, $m)) {
            $fetcherUrl = $m[1];
        }
        if (preg_match("/subscriptionUrl:\s*'([^']*)'/", $inlineScript, $m)) {
            $fetcherSubUrl = $m[1];
        }
    }

    $styleBlock = '';
    if (preg_match('/<style>(.*?)<\/style>/is', $head, $m)) {
        $styleBlock = $m[1];
    }

    $cssTokens = [
        'body',
        'margin: 0',
        'overflow: hidden',
        '#graphiql',
        'height: 100dvh',
        '#graphiql-loading',
        'font-size: 4rem',
        '.docExplorerWrap',
        'overflow: auto !important',
    ];
    $cssPresent = [];
    foreach ($cssTokens as $token) {
        $cssPresent[$token] = str_contains($styleBlock, $token);
    }

    return [
        'has_doctype' => stripos(ltrim($html), '<!DOCTYPE html>') === 0,
        'html_lang' => $htmlLang,
        'meta_charset' => $charset,
        'meta_viewport' => $viewport,
        'title' => $title,
        'css_tokens' => $cssPresent,
        'head_scripts' => array_values($headScriptMatches[1]),
        'head_stylesheets' => array_values($stylesheetMatches[1]),
        'favicon_href' => $favicon,
        'has_graphiql_div' => str_contains($body, '<div id="graphiql">'),
        'loading_text' => $loadingText,
        'body_scripts' => array_values($bodyScriptMatches[1]),
        'fetcher_url' => $fetcherUrl,
        'fetcher_subscription_url' => $fetcherSubUrl,
        'has_explorer_plugin' => $inlineScript !== null && str_contains($inlineScript, 'GraphiQLPluginExplorer.explorerPlugin()'),
        'has_react_dom_render' => $inlineScript !== null && str_contains($inlineScript, 'ReactDOM.render('),
        'has_sri_attributes' => str_contains($html, 'integrity='),
        'has_nonce_attributes' => str_contains($html, 'nonce='),
    ];
}

/**
 * Remove all local asset files created under public/vendor/graphiql.
 */
function cleanupLocalAssets(Application $app): void
{
    $paths = [
        GraphiQLAsset::REACT_JS_LOCAL_PATH,
        GraphiQLAsset::REACT_DOM_JS_LOCAL_PATH,
        GraphiQLAsset::GRAPHIQL_CSS_LOCAL_PATH,
        GraphiQLAsset::PLUGIN_EXPLORER_CSS_LOCAL_PATH,
        GraphiQLAsset::FAVICON_LOCAL_PATH,
        GraphiQLAsset::GRAPHIQL_JS_LOCAL_PATH,
        GraphiQLAsset::PLUGIN_EXPLORER_JS_LOCAL_PATH,
    ];
    foreach ($paths as $local) {
        $full = GraphiQLAsset::publicPath($local);
        if (file_exists($full)) {
            unlink($full);
        }
    }
    $vendorDir = dirname(GraphiQLAsset::publicPath(GraphiQLAsset::REACT_JS_LOCAL_PATH));
    if (is_dir($vendorDir)) {
        @rmdir($vendorDir);
    }
}

/**
 * Collect GraphiQL routes registered on the Laravel router.
 *
 * @return list<array<string, mixed>>
 */
function collectGraphiqlRoutes(Application $app): array
{
    $routes = [];
    /** @var Route $route */
    foreach ($app['router']->getRoutes() as $route) {
        if ($route->getActionName() !== GraphiQLController::class) {
            continue;
        }
        $middleware = $route->gatherMiddleware();
        $routes[] = [
            'uri' => $route->uri(),
            'methods' => array_values($route->methods()),
            'name' => $route->getName(),
            'domain' => $route->getDomain(),
            'prefix' => $route->getPrefix(),
            'middleware' => array_values(array_map(static fn (mixed $m): string => is_string($m) ? $m : get_debug_type($m), $middleware)),
            'action' => $route->getActionName(),
        ];
    }

    return $routes;
}

/**
 * Invoke protected GraphiQLController::maybeURL(?string $endpoint).
 */
function callMaybeUrl(Application $app, ?string $endpoint): ?string
{
    $controller = $app->make(GraphiQLController::class);
    $method = new ReflectionMethod(GraphiQLController::class, 'maybeURL');
    /** @var ?string $result */
    $result = $method->invoke($controller, $endpoint);

    return $result;
}

// =============================================================================
// 1. Configuration fixtures (config.json)
// =============================================================================

$configCases = [];

// Clear env overrides before loading default config file.
putenv('GRAPHIQL_ENABLED');
unset($_ENV['GRAPHIQL_ENABLED'], $_SERVER['GRAPHIQL_ENABLED']);
putenv('GRAPHIQL_SUBSCRIPTION_ENDPOINT');
unset($_ENV['GRAPHIQL_SUBSCRIPTION_ENDPOINT'], $_SERVER['GRAPHIQL_SUBSCRIPTION_ENDPOINT']);

$rawDefaultConfig = require GraphiQLServiceProvider::CONFIG_PATH;
$configCases[] = [
    'id' => 'config:defaults',
    'env' => new stdClass,
    'config' => $rawDefaultConfig,
];

putenv('GRAPHIQL_ENABLED=true');
$_ENV['GRAPHIQL_ENABLED'] = 'true';
$configCases[] = [
    'id' => 'config:enabled-env-true',
    'env' => ['GRAPHIQL_ENABLED' => 'true'],
    'enabled' => (require GraphiQLServiceProvider::CONFIG_PATH)['enabled'],
];

putenv('GRAPHIQL_ENABLED=false');
$_ENV['GRAPHIQL_ENABLED'] = 'false';
$configCases[] = [
    'id' => 'config:enabled-env-false',
    'env' => ['GRAPHIQL_ENABLED' => 'false'],
    'enabled' => (require GraphiQLServiceProvider::CONFIG_PATH)['enabled'],
];

putenv('GRAPHIQL_ENABLED');
unset($_ENV['GRAPHIQL_ENABLED'], $_SERVER['GRAPHIQL_ENABLED']);
$prodApp = (new AppFactory([], 'production'))->boot();
$configCases[] = [
    'id' => 'config:enabled-unset-in-production',
    'app_env' => $prodApp['config']->get('app.env'),
    'enabled' => $prodApp['config']->get('graphiql.enabled'),
    'routes_registered' => count(collectGraphiqlRoutes($prodApp)),
];

putenv('GRAPHIQL_SUBSCRIPTION_ENDPOINT=wss://api.example.com/graphql');
$_ENV['GRAPHIQL_SUBSCRIPTION_ENDPOINT'] = 'wss://api.example.com/graphql';
$subConfig = require GraphiQLServiceProvider::CONFIG_PATH;
$configCases[] = [
    'id' => 'config:subscription-endpoint-env',
    'env' => ['GRAPHIQL_SUBSCRIPTION_ENDPOINT' => 'wss://api.example.com/graphql'],
    'subscription_endpoint' => $subConfig['routes']['/graphiql']['subscription-endpoint'],
];
putenv('GRAPHIQL_SUBSCRIPTION_ENDPOINT');
unset($_ENV['GRAPHIQL_SUBSCRIPTION_ENDPOINT'], $_SERVER['GRAPHIQL_SUBSCRIPTION_ENDPOINT']);

$multiConfig = [
    'routes' => [
        '/graphiql' => [
            'name' => 'graphiql.public',
            'endpoint' => '/graphql',
            'subscription-endpoint' => null,
        ],
        '/admin/graphiql' => [
            'name' => 'graphiql.admin',
            'endpoint' => '/admin/graphql',
            'subscription-endpoint' => 'wss://admin.example.com/graphql',
            'middleware' => ['web'],
        ],
    ],
];
$multiApp = (new AppFactory($multiConfig))->boot();
$configCases[] = [
    'id' => 'config:multiple-routes',
    'routes' => $multiApp['config']->get('graphiql.routes'),
    'registered_uris' => array_column(collectGraphiqlRoutes($multiApp), 'uri'),
];

// =============================================================================
// 2. Asset and command fixtures (assets.json)
// =============================================================================

$assetCases = [];

$assetMap = [
    'react_js' => [
        'local_path' => GraphiQLAsset::REACT_JS_LOCAL_PATH,
        'source_url' => GraphiQLAsset::REACT_JS_SOURCE_URL,
        'method' => 'reactJS',
    ],
    'react_dom_js' => [
        'local_path' => GraphiQLAsset::REACT_DOM_JS_LOCAL_PATH,
        'source_url' => GraphiQLAsset::REACT_DOM_JS_SOURCE_URL,
        'method' => 'reactDOMJS',
    ],
    'graphiql_css' => [
        'local_path' => GraphiQLAsset::GRAPHIQL_CSS_LOCAL_PATH,
        'source_url' => GraphiQLAsset::GRAPHIQL_CSS_SOURCE_URL,
        'method' => 'graphiQLCSS',
    ],
    'plugin_explorer_css' => [
        'local_path' => GraphiQLAsset::PLUGIN_EXPLORER_CSS_LOCAL_PATH,
        'source_url' => GraphiQLAsset::PLUGIN_EXPLORER_CSS_SOURCE_URL,
        'method' => 'pluginExplorerCSS',
    ],
    'favicon' => [
        'local_path' => GraphiQLAsset::FAVICON_LOCAL_PATH,
        'source_url' => GraphiQLAsset::FAVICON_SOURCE_URL,
        'method' => 'favicon',
    ],
    'graphiql_js' => [
        'local_path' => GraphiQLAsset::GRAPHIQL_JS_LOCAL_PATH,
        'source_url' => GraphiQLAsset::GRAPHIQL_JS_SOURCE_URL,
        'method' => 'graphiQLJS',
    ],
    'plugin_explorer_js' => [
        'local_path' => GraphiQLAsset::PLUGIN_EXPLORER_JS_LOCAL_PATH,
        'source_url' => GraphiQLAsset::PLUGIN_EXPLORER_JS_SOURCE_URL,
        'method' => 'pluginExplorerJS',
    ],
];

$assetCases[] = [
    'id' => 'asset:constants',
    'assets' => array_map(
        static fn (array $entry): array => [
            'local_path' => $entry['local_path'],
            'source_url' => $entry['source_url'],
        ],
        $assetMap,
    ),
];

$assetApp = (new AppFactory([], 'testing', 'http://localhost'))->boot();
cleanupLocalAssets($assetApp);

$cdnResolved = [];
foreach ($assetMap as $key => $entry) {
    $method = $entry['method'];
    $cdnResolved[$key] = GraphiQLAsset::$method();
}
$assetCases[] = [
    'id' => 'asset:available-cdn-fallback',
    'resolved' => $cdnResolved,
];

// Create all 7 local asset files and check resolution.
foreach ($assetMap as $entry) {
    $fullPath = GraphiQLAsset::publicPath($entry['local_path']);
    @mkdir(dirname($fullPath), 0o755, true);
    file_put_contents($fullPath, "/* synthetic local asset */\n");
}
$localResolved = [];
foreach ($assetMap as $key => $entry) {
    $method = $entry['method'];
    $localResolved[$key] = GraphiQLAsset::$method();
}
$assetCases[] = [
    'id' => 'asset:available-local-override',
    'app_url' => 'http://localhost',
    'resolved' => $localResolved,
];

// Partial local override: keep only react_js and favicon locally.
cleanupLocalAssets($assetApp);
foreach (['react_js', 'favicon'] as $onlyLocal) {
    $fullPath = GraphiQLAsset::publicPath($assetMap[$onlyLocal]['local_path']);
    @mkdir(dirname($fullPath), 0o755, true);
    file_put_contents($fullPath, "/* synthetic partial asset */\n");
}
$partialResolved = [];
foreach ($assetMap as $key => $entry) {
    $method = $entry['method'];
    $partialResolved[$key] = GraphiQLAsset::$method();
}
$assetCases[] = [
    'id' => 'asset:available-partial-local',
    'present_locally' => ['react_js', 'favicon'],
    'resolved' => $partialResolved,
];
cleanupLocalAssets($assetApp);

$basePath = $assetApp->basePath();
$samplePublicPath = GraphiQLAsset::publicPath(GraphiQLAsset::GRAPHIQL_JS_LOCAL_PATH);
$assetCases[] = [
    'id' => 'asset:public-path',
    'input' => GraphiQLAsset::GRAPHIQL_JS_LOCAL_PATH,
    'relative_to_base_path' => ltrim(str_replace($basePath, '', $samplePublicPath), '/'),
];

$httpLocalUrl = GraphiQLAsset::localURL(GraphiQLAsset::GRAPHIQL_JS_LOCAL_PATH);
$httpsAssetApp = (new AppFactory([], 'testing', 'https://api.example.com'))->boot();
$httpsAssetApp['url']->forceRootUrl('https://api.example.com');
$httpsAssetApp['url']->forceScheme('https');
$httpsLocalUrl = GraphiQLAsset::localURL(GraphiQLAsset::GRAPHIQL_JS_LOCAL_PATH);

$assetRootApp = (new AppFactory(
    [],
    'testing',
    'http://localhost',
    static function (Application $app): void {
        $app['config']->set('app.asset_url', 'https://assets.example.com/static');
    },
))->boot();
$assetRootUrl = GraphiQLAsset::localURL(GraphiQLAsset::GRAPHIQL_JS_LOCAL_PATH);

$assetCases[] = [
    'id' => 'asset:local-url',
    'input' => GraphiQLAsset::GRAPHIQL_JS_LOCAL_PATH,
    'http_localhost' => $httpLocalUrl,
    'https_custom' => $httpsLocalUrl,
    'asset_url_root' => 'https://assets.example.com/static',
    'with_asset_url' => $assetRootUrl,
];

$consoleKernel = $assetApp->make(ConsoleKernel::class);
$commands = $consoleKernel->all();
$downloadCommand = $commands['graphiql:download-assets'];
assert($downloadCommand instanceof DownloadAssetsCommand);
$downloadCmdRef = new ReflectionClass(DownloadAssetsCommand::class);
$downloadCmdSrc = (string) file_get_contents((string) $downloadCmdRef->getFileName());
preg_match("/'timeout'\s*=>\s*(\d+)/", $downloadCmdSrc, $timeoutMatch);
preg_match('/retry\(\s*\[([0-9,\s]+)\]/', $downloadCmdSrc, $retryMatch);
$parsedBackoff = isset($retryMatch[1])
    ? array_map('intval', array_map('trim', explode(',', $retryMatch[1])))
    : [];
$assetCases[] = [
    'id' => 'command:download-assets-metadata',
    'registered' => array_key_exists('graphiql:download-assets', $commands),
    'name' => $downloadCommand->getName(),
    'description' => $downloadCommand->getDescription(),
    'download_order' => [
        GraphiQLAsset::REACT_JS_LOCAL_PATH,
        GraphiQLAsset::REACT_DOM_JS_LOCAL_PATH,
        GraphiQLAsset::GRAPHIQL_CSS_LOCAL_PATH,
        GraphiQLAsset::PLUGIN_EXPLORER_CSS_LOCAL_PATH,
        GraphiQLAsset::GRAPHIQL_JS_LOCAL_PATH,
        GraphiQLAsset::PLUGIN_EXPLORER_JS_LOCAL_PATH,
        GraphiQLAsset::FAVICON_LOCAL_PATH,
    ],
    'timeout_seconds' => isset($timeoutMatch[1]) ? (int) $timeoutMatch[1] : null,
    'retry_backoff_ms' => $parsedBackoff,
];

// =============================================================================
// 3. Routing, controller, and provider fixtures (routes.json)
// =============================================================================

$routeCases = [];

$defaultApp = (new AppFactory())->boot();
cleanupLocalAssets($defaultApp);
$defaultResp = dispatchGet($defaultApp, '/graphiql');
$routeCases[] = [
    'id' => 'route:default-registered',
    'routes' => collectGraphiqlRoutes($defaultApp),
    'response_status' => $defaultResp['status'],
    'content_type_is_html' => str_starts_with((string) $defaultResp['content_type'], 'text/html'),
];

$disabledApp = (new AppFactory(['enabled' => false]))->boot();
$disabledResp = dispatchGet($disabledApp, '/graphiql');
$routeCases[] = [
    'id' => 'route:disabled-not-registered',
    'routes' => collectGraphiqlRoutes($disabledApp),
    'response_status' => $disabledResp['status'],
];

$multiRouteApp = (new AppFactory([
    'routes' => [
        '/graphiql' => [
            'name' => 'graphiql.v1',
            'endpoint' => '/graphql',
        ],
        '/v2/graphiql' => [
            'name' => 'graphiql.v2',
            'endpoint' => '/v2/graphql',
            'subscription-endpoint' => 'wss://example.com/v2/graphql',
        ],
    ],
]))->boot();
$v1Resp = dispatchGet($multiRouteApp, '/graphiql');
$v2Resp = dispatchGet($multiRouteApp, '/v2/graphiql');
$routeCases[] = [
    'id' => 'route:multiple-routes',
    'routes' => collectGraphiqlRoutes($multiRouteApp),
    'v1_status' => $v1Resp['status'],
    'v1_fetcher_url' => extractHtmlFacts($v1Resp['body'])['fetcher_url'],
    'v2_status' => $v2Resp['status'],
    'v2_fetcher_url' => extractHtmlFacts($v2Resp['body'])['fetcher_url'],
    'v2_fetcher_subscription_url' => extractHtmlFacts($v2Resp['body'])['fetcher_subscription_url'],
];

$namedApp = (new AppFactory([
    'routes' => [
        '/custom-ide' => [
            'name' => 'custom.graphiql',
            'endpoint' => '/graphql',
        ],
    ],
]))->boot();
$routeCases[] = [
    'id' => 'route:name-custom',
    'routes' => collectGraphiqlRoutes($namedApp),
    'named_url' => $namedApp['url']->route('custom.graphiql'),
];

$mwApp = (new AppFactory([
    'routes' => [
        '/graphiql' => [
            'name' => 'graphiql',
            'endpoint' => '/graphql',
            'middleware' => [MarkerHeaderMiddleware::class.':custom-tag'],
        ],
    ],
]))->boot();
$mwResp = dispatchGet($mwApp, '/graphiql');
$routeCases[] = [
    'id' => 'route:middleware-attached',
    'routes' => collectGraphiqlRoutes($mwApp),
    'response_status' => $mwResp['status'],
    'marker_header' => $mwResp['headers']['x-graphiql-test'] ?? null,
];

$prefixApp = (new AppFactory([
    'routes' => [
        '/graphiql' => [
            'name' => 'graphiql',
            'prefix' => 'admin',
            'endpoint' => '/admin/graphql',
        ],
    ],
]))->boot();
$prefixResp = dispatchGet($prefixApp, '/admin/graphiql');
$routeCases[] = [
    'id' => 'route:prefix',
    'routes' => collectGraphiqlRoutes($prefixApp),
    'get_prefixed_status' => $prefixResp['status'],
];

$domainApp = (new AppFactory([
    'routes' => [
        '/graphiql' => [
            'name' => 'graphiql',
            'domain' => 'graphql.example.com',
            'endpoint' => '/graphql',
        ],
    ],
]))->boot();
$domainMatch = dispatchGet($domainApp, 'http://graphql.example.com/graphiql');
$domainMiss = dispatchGet($domainApp, 'http://other.example.com/graphiql');
$routeCases[] = [
    'id' => 'route:domain',
    'routes' => collectGraphiqlRoutes($domainApp),
    'matching_host_status' => $domainMatch['status'],
    'other_host_status' => $domainMiss['status'],
];

$rootApp = (new AppFactory([
    'routes' => [
        '/' => [
            'name' => 'graphiql.root',
            'endpoint' => '/graphql',
        ],
    ],
]))->boot();
$rootResp = dispatchGet($rootApp, '/');
$routeCases[] = [
    'id' => 'route:path-root',
    'routes' => collectGraphiqlRoutes($rootApp),
    'response_status' => $rootResp['status'],
    'fetcher_url' => extractHtmlFacts($rootResp['body'])['fetcher_url'],
];

$trailingResp = dispatchGet($defaultApp, '/graphiql/');
$routeCases[] = [
    'id' => 'route:path-trailing-slash',
    'response_status' => $trailingResp['status'],
    'fetcher_url' => extractHtmlFacts($trailingResp['body'])['fetcher_url'],
];

$controller = $defaultApp->make(GraphiQLController::class);
$missingError = null;
try {
    $controller($defaultApp['config'], Request::create('/unknown', 'GET'));
} catch (NotFoundHttpException $e) {
    $missingError = [
        'status' => $e->getStatusCode(),
        'message' => $e->getMessage(),
    ];
}
$routeCases[] = [
    'id' => 'route:path-unconfigured-404',
    'request_path' => '/unknown',
    'error' => $missingError,
];

$routeCases[] = [
    'id' => 'controller:maybe-url',
    'inputs' => [
        'null' => callMaybeUrl($defaultApp, null),
        'relative' => callMaybeUrl($defaultApp, '/graphql'),
        'https' => callMaybeUrl($defaultApp, 'https://api.example.com/graphql'),
        'wss' => callMaybeUrl($defaultApp, 'wss://api.example.com/graphql'),
        'javascript' => callMaybeUrl($defaultApp, 'javascript:alert(1)'),
    ],
    'javascript_filter_validate_url' => filter_var('javascript:alert(1)', FILTER_VALIDATE_URL) !== false,
];

$publishesConfig = ServiceProvider::pathsToPublish(GraphiQLServiceProvider::class, 'graphiql-config');
$publishesView = ServiceProvider::pathsToPublish(GraphiQLServiceProvider::class, 'graphiql-view');
$viewHints = $defaultApp['view']->getFinder()->getHints();
$routeCases[] = [
    'id' => 'provider:publishes-and-views',
    'view_namespace_registered' => array_key_exists('graphiql', $viewHints),
    'publish_config_count' => count($publishesConfig),
    'publish_view_count' => count($publishesView),
    'download_command_registered' => array_key_exists('graphiql:download-assets', $defaultApp->make(ConsoleKernel::class)->all()),
];

// =============================================================================
// 4. Rendered HTML facts fixtures (render.json)
// =============================================================================

$renderCases = [];

$renderDefaultApp = (new AppFactory())->boot();
cleanupLocalAssets($renderDefaultApp);
$renderDefaultResp = dispatchGet($renderDefaultApp, '/graphiql');
$renderCases[] = [
    'id' => 'render:default',
    'status' => $renderDefaultResp['status'],
    'facts' => extractHtmlFacts($renderDefaultResp['body']),
];

$renderCustomApp = (new AppFactory([
    'routes' => [
        '/graphiql' => [
            'name' => 'graphiql',
            'endpoint' => 'https://api.example.com/graphql',
            'subscription-endpoint' => 'wss://api.example.com/graphql',
        ],
    ],
]))->boot();
cleanupLocalAssets($renderCustomApp);
$renderCustomResp = dispatchGet($renderCustomApp, '/graphiql');
$renderCases[] = [
    'id' => 'render:custom-endpoints',
    'status' => $renderCustomResp['status'],
    'facts' => extractHtmlFacts($renderCustomResp['body']),
];

$omittedEndpointApp = (new AppFactory([
    'routes' => [
        '/custom-no-endpoint' => [
            'name' => 'graphiql.no-endpoint',
        ],
    ],
]))->boot();
$omittedEndpointResp = dispatchGet($omittedEndpointApp, '/custom-no-endpoint');
$renderCases[] = [
    'id' => 'render:omitted-endpoint',
    'status' => $omittedEndpointResp['status'],
    'fetcher_url' => extractHtmlFacts($omittedEndpointResp['body'])['fetcher_url'],
    'fetcher_subscription_url' => extractHtmlFacts($omittedEndpointResp['body'])['fetcher_subscription_url'],
];

// Render with local assets present.
foreach ($assetMap as $entry) {
    $fullPath = GraphiQLAsset::publicPath($entry['local_path']);
    @mkdir(dirname($fullPath), 0o755, true);
    file_put_contents($fullPath, "/* synthetic local asset */\n");
}
$renderLocalResp = dispatchGet($renderDefaultApp, '/graphiql');
$renderCases[] = [
    'id' => 'render:local-assets',
    'status' => $renderLocalResp['status'],
    'facts' => extractHtmlFacts($renderLocalResp['body']),
];
cleanupLocalAssets($renderDefaultApp);

// Render with JS-breaking / HTML-breaking characters in endpoint URL.
$trickyEndpoint = "/graphql?a='&b=</script>\\";
$renderEscapeApp = (new AppFactory([
    'routes' => [
        '/graphiql' => [
            'name' => 'graphiql',
            'endpoint' => $trickyEndpoint,
            'subscription-endpoint' => "wss://example.com/sub?q='</script>",
        ],
    ],
]))->boot();
$renderEscapeResp = dispatchGet($renderEscapeApp, '/graphiql');
$escapeBody = $renderEscapeResp['body'];
$urlLine = null;
if (preg_match('/url:\s*\'[^\n]*\',/', $escapeBody, $m)) {
    $urlLine = trim($m[0]);
}
$renderCases[] = [
    'id' => 'render:escaping-special-chars',
    'endpoint_input' => $trickyEndpoint,
    'php_url_line' => $urlLine,
    'php_html_escapes_angle_brackets_in_js' => str_contains((string) $urlLine, '&lt;/script&gt;'),
    'php_uses_html_entities_in_js' => str_contains((string) $urlLine, '&#039;'),
    'php_leaves_raw_backslash' => str_contains((string) $urlLine, "\\'"),
];

// Custom view override for graphiql::index.
$customViewDir = sys_get_temp_dir().'/graphiql-custom-view-'.getmypid();
@mkdir($customViewDir, 0o755, true);
file_put_contents($customViewDir.'/index.blade.php', 'CUSTOM_VIEW url={{ $url }} sub={{ $subscriptionUrl }}');
try {
    $customViewApp = (new AppFactory(
        [
            'routes' => [
                '/graphiql' => [
                    'name' => 'graphiql',
                    'endpoint' => '/custom-graphql',
                    'subscription-endpoint' => 'wss://example.com/ws',
                ],
            ],
        ],
        'testing',
        'http://localhost',
        static function (Application $app) use ($customViewDir): void {
            $app->booted(static function () use ($app, $customViewDir): void {
                $app['view']->prependNamespace('graphiql', $customViewDir);
            });
        },
    ))->boot();
    $customViewResp = dispatchGet($customViewApp, '/graphiql');
    $renderCases[] = [
        'id' => 'render:custom-view-override',
        'status' => $customViewResp['status'],
        'body' => trim($customViewResp['body']),
    ];
} finally {
    @unlink($customViewDir.'/index.blade.php');
    @rmdir($customViewDir);
}

// =============================================================================
// Write fixtures and manifest
// =============================================================================

$fixturesDir = dirname(__DIR__).'/fixtures';
@mkdir($fixturesDir, 0o755, true);

$files = [
    'config.json' => $configCases,
    'assets.json' => $assetCases,
    'routes.json' => $routeCases,
    'render.json' => $renderCases,
];

$totalCases = 0;
foreach ($files as $filename => $cases) {
    $totalCases += count($cases);
    file_put_contents(
        $fixturesDir.'/'.$filename,
        json_encode(['cases' => $cases], JSON_PRETTY_PRINT | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES)."\n",
    );
}

$lock = json_decode((string) file_get_contents(__DIR__.'/composer.lock'), true, 512, JSON_THROW_ON_ERROR);
$packages = [];
foreach ($lock['packages'] as $pkg) {
    if (in_array($pkg['name'], [
        'laravel/framework',
        'mll-lab/laravel-graphiql',
        'orchestra/testbench',
    ], true)) {
        $packages[$pkg['name']] = (string) $pkg['version'];
    }
}
ksort($packages);

$manifest = [
    'format_version' => 1,
    'generator' => 'conformance/php/generate.php',
    'php' => PHP_MAJOR_VERSION.'.'.PHP_MINOR_VERSION,
    'packages' => $packages,
    'upstream_commit' => 'b70645ca18eb90fda7cb3b6791d8de0e379b18ed',
    'cases' => $totalCases,
    'files' => array_keys($files),
];

file_put_contents(
    $fixturesDir.'/manifest.json',
    json_encode($manifest, JSON_PRETTY_PRINT | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES)."\n",
);

fwrite(STDOUT, sprintf("Generated %d conformance cases across %d files.\n", $totalCases, count($files)));
