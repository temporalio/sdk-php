<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Workflow;

use PHPUnit\Framework\TestCase;
use Temporal\Interceptor\WorkflowOutboundCalls\ExecuteNexusOperationInput;
use Temporal\Workflow\NexusOperationCancellationType;
use Temporal\Workflow\NexusOperationOptions;

final class WorkflowContextNexusOptionsTestCase extends TestCase
{
    public function testInterceptorEndpointAndServiceRewritesAreHonored(): void
    {
        $options = NexusOperationOptions::new()
            ->withEndpoint('orig-ep')
            ->withService('OrderService')
            ->withCancellationType(NexusOperationCancellationType::Abandon);
        $input = $this->makeInput($options)->with(endpoint: 'new-ep', service: 'NewService');

        $effective = $input->effectiveOptions();

        self::assertSame('new-ep', $effective->endpoint);
        self::assertSame('NewService', $effective->service);
        self::assertSame(NexusOperationCancellationType::Abandon, $effective->cancellationType);
    }

    public function testUntouchedInputReturnsOriginalOptionsInstance(): void
    {
        $options = NexusOperationOptions::new()
            ->withEndpoint('orig-ep')
            ->withService('OrderService');

        self::assertSame($options, $this->makeInput($options)->effectiveOptions());
    }

    private function makeInput(NexusOperationOptions $options): ExecuteNexusOperationInput
    {
        return new ExecuteNexusOperationInput(
            $options->endpoint,
            $options->service,
            'place-order',
            [],
            $options,
            null,
        );
    }
}
