<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Nexus;

use PHPUnit\Framework\MockObject\MockObject;
use Temporal\Client\WorkflowClientInterface;
use Temporal\Internal\Nexus\NexusContext;
use Temporal\Nexus\Handler\OperationContext;
use Temporal\Nexus\Nexus;
use PHPUnit\Framework\Attributes\CoversClass;
use Temporal\Nexus\NexusOperationContext;
use Temporal\Tests\Unit\AbstractUnit;
use Temporal\Worker\Environment\Environment;
use Temporal\Worker\Environment\EnvironmentInterface;

#[CoversClass(Nexus::class)]
final class NexusContextAccessorTestCase extends AbstractUnit
{
    private EnvironmentInterface $env;

    protected function setUp(): void
    {
        parent::setUp();
        $this->env = new Environment();
    }

    protected function tearDown(): void
    {
        Nexus::setCurrentContext(null);
    }

    public function testOutsideDispatchThrows(): void
    {
        $this->expectException(\LogicException::class);
        $this->expectExceptionMessage('The Nexus facade can be used only inside a Nexus operation handler.');
        Nexus::getOperationContext();
    }

    public function testReturnsCurrentContext(): void
    {
        /** @var WorkflowClientInterface&MockObject $client */
        $client = $this->createMock(WorkflowClientInterface::class);
        $ctx = new NexusOperationContext('ns', 'tq');

        Nexus::setCurrentContext(new NexusContext(
            current: new OperationContext(service: 'svc', operation: 'op', env: $this->env),
            operation: $ctx,
            workflowClient: $client,
        ));

        self::assertSame($ctx, Nexus::getOperationContext());
    }

    public function testPublicContextDoesNotExposeWorkflowClient(): void
    {
        self::assertFalse(\property_exists(NexusOperationContext::class, 'workflowClient'));
    }

    public function testClearingRestoresOutsideBehavior(): void
    {
        Nexus::setCurrentContext(new NexusContext(
            current: new OperationContext(service: 'svc', operation: 'op', env: $this->env),
            operation: new NexusOperationContext('ns', 'tq'),
        ));
        Nexus::setCurrentContext(null);

        $this->expectException(\LogicException::class);
        $this->expectExceptionMessage('The Nexus facade can be used only inside a Nexus operation handler.');
        Nexus::getOperationContext();
    }
}
