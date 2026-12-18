<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\App\Runtime;

use Temporal\Common\SearchAttributes\ValueType;
use Temporal\Testing\Environment;

final class TemporalStarter
{
    private const DEFAULT_HTTP_PORT = '7243';

    public function __construct(
        private Environment $environment,
    ) {
        \register_shutdown_function(fn() => $this->stop());
    }

    public static function httpPort(): string
    {
        return \getenv('TEMPORAL_HTTP_PORT') ?: self::DEFAULT_HTTP_PORT;
    }

    public function start(): void
    {
        if ($this->environment->isTemporalRunning()) {
            return;
        }

        $headless = \getenv('TEMPORAL_HEADLESS') === 'true';

        $this->environment->startTemporalServer(
            parameters: [
                '--http-port', self::httpPort(),
                '--dynamic-config-value', 'frontend.enableUpdateWorkflowExecution=true',
                '--dynamic-config-value', 'frontend.enableUpdateWorkflowExecutionAsyncAccepted=true',
                '--dynamic-config-value', 'frontend.enableExecuteMultiOperation=true',
                '--dynamic-config-value', 'system.enableEagerWorkflowStart=true',
                '--dynamic-config-value', 'frontend.activityAPIsEnabled=true',
                '--dynamic-config-value', 'nexusoperation.enableStandalone=true',
                '--dynamic-config-value', 'frontend.workerVersioningWorkflowAPIs=true',
                '--dynamic-config-value', 'system.enableDeploymentVersions=true',
                ...$headless ? ['--headless'] : [],
            ],
            searchAttributes: [
                'foo' => ValueType::Text->value,
                'bar' => ValueType::Int->value,
                'testBool' => ValueType::Bool,
                'testInt' => ValueType::Int,
                'testFloat' => ValueType::Float,
                'testText' => ValueType::Text,
                'testKeyword' => ValueType::Keyword,
                'testKeywordList' => ValueType::KeywordList,
                'testDatetime' => ValueType::Datetime,
            ],
        );
    }

    /**
     * @return bool Returns true if the server was stopped successfully, false if it was not started.
     */
    public function stop(): void
    {
        $this->environment->stop();
    }
}
