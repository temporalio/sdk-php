<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Nexus;

use PHPUnit\Framework\MockObject\MockObject;
use Temporal\Client\WorkflowClientInterface;
use Temporal\Internal\Nexus\NexusContext;
use Temporal\Nexus\Handler\OperationContext;
use Temporal\Nexus\Nexus;
use PHPUnit\Framework\Attributes\CoversClass;
use Temporal\Nexus\NexusOperationInfo;
use Temporal\Tests\Unit\AbstractUnit;

#[CoversClass(Nexus::class)]
final class NexusContextAccessorTestCase extends AbstractUnit
{
    protected function tearDown(): void
    {
        Nexus::setCurrentContext(null);
    }

    public function testOutsideDispatchThrows(): void
    {
        $this->expectException(\LogicException::class);
        $this->expectExceptionMessage('The Nexus facade can be used only inside a Nexus operation handler.');
        Nexus::getInfo();
    }

    public function testReturnsCurrentContext(): void
    {
        /** @var WorkflowClientInterface&MockObject $client */
        $client = $this->createMock(WorkflowClientInterface::class);
        $ctx = new NexusOperationInfo('ns', 'tq');

        Nexus::setCurrentContext(new NexusContext(
            current: new OperationContext(service: 'svc', operation: 'op'),
            operation: $ctx,
            workflowClient: $client,
        ));

        self::assertSame($ctx, Nexus::getInfo());
    }

    public function testPublicContextDoesNotExposeWorkflowClient(): void
    {
        self::assertFalse(\property_exists(NexusOperationInfo::class, 'workflowClient'));
    }

    public function testClearingRestoresOutsideBehavior(): void
    {
        Nexus::setCurrentContext(new NexusContext(
            current: new OperationContext(service: 'svc', operation: 'op'),
            operation: new NexusOperationInfo('ns', 'tq'),
        ));
        Nexus::setCurrentContext(null);

        $this->expectException(\LogicException::class);
        $this->expectExceptionMessage('The Nexus facade can be used only inside a Nexus operation handler.');
        Nexus::getInfo();
    }
}
