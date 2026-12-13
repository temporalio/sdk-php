<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Exception;

use Temporal\Api\Enums\V1\TimeoutType;
use Temporal\DataConverter\EncodedValues;
use Temporal\DataConverter\ValuesInterface;
use Temporal\DataConverter\WorkflowSerializationContext;
use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Exception\Failure\TemporalFailure;
use Temporal\Exception\Failure\TimeoutFailure;
use Temporal\Tests\Unit\AbstractUnit;

#[\Testo\Codecov\Covers(TemporalFailure::class)]
#[\Testo\Codecov\Covers(ApplicationFailure::class)]
#[\Testo\Codecov\Covers(CanceledFailure::class)]
#[\Testo\Codecov\Covers(TimeoutFailure::class)]
final class TemporalFailureSerializationContextTestCase extends AbstractUnit
{
    #[\Testo\Test]
    public function testApplicationFailureBindsDetails(): void
    {
        $context = new WorkflowSerializationContext('ns', 'workflow-id');
        $failure = new ApplicationFailure('boom', 'Boom', true, EncodedValues::fromValues(['detail']));

        $failure->setSerializationContext($context);
        \Testo\Assert::equals($failure->getDetails()->getSerializationContext(), $context);
        \Testo\Assert::same($failure->getDetails()->getValues(), ['detail']);
    }

    #[\Testo\Test]
    public function testCanceledFailureBindsDetails(): void
    {
        $context = new WorkflowSerializationContext('ns', 'workflow-id');
        $failure = new CanceledFailure('canceled', EncodedValues::fromValues(['detail']));

        $failure->setSerializationContext($context);

        \Testo\Assert::equals($failure->getDetails()->getSerializationContext(), $context);
    }

    #[\Testo\Test]
    public function testTimeoutFailureBindsLastHeartbeatDetails(): void
    {
        $context = new WorkflowSerializationContext('ns', 'workflow-id');
        $failure = new TimeoutFailure('timeout', EncodedValues::fromValues(['beat']), TimeoutType::TIMEOUT_TYPE_HEARTBEAT);

        $failure->setSerializationContext($context);

        \Testo\Assert::equals($failure->getLastHeartbeatDetails()->getSerializationContext(), $context);
    }

    #[\Testo\Test]
    public function testContextReachesCauseThroughWrappingFailure(): void
    {
        $context = new WorkflowSerializationContext('ns', 'workflow-id');
        $cause = new ApplicationFailure('boom', 'Boom', true, EncodedValues::fromValues(['detail']));
        $failure = new ActivityFailure(1, 2, 'DoWork', 'activity-id', 0, 'identity', $cause);

        $failure->setSerializationContext($context);

        \Testo\Assert::equals($cause->getDetails()->getSerializationContext(), $context);
    }

    #[\Testo\Test]
    public function testContextReachesFailureBehindPlainException(): void
    {
        $context = new WorkflowSerializationContext('ns', 'workflow-id');
        $cause = new ApplicationFailure('inner', 'Inner', true, EncodedValues::fromValues(['detail']));
        $failure = new ApplicationFailure('outer', 'Outer', true, null, new \RuntimeException('plain', 0, $cause));

        $failure->setSerializationContext($context);

        \Testo\Assert::equals($cause->getDetails()->getSerializationContext(), $context);
    }

    #[\Testo\Test]
    public function testAlreadyBoundDetailsKeepTheirContext(): void
    {
        $activityContext = new WorkflowSerializationContext('ns', 'activity-side');
        $failure = new ApplicationFailure('boom', 'Boom', true, EncodedValues::fromValues(['detail']));
        $failure->setSerializationContext($activityContext);

        $failure->setSerializationContext(new WorkflowSerializationContext('ns', 'workflow-side'));

        \Testo\Assert::same($failure->getDetails()->getSerializationContext(), $activityContext);
    }

    #[\Testo\Test]
    public function testCustomDetailsWithoutContextSupportAreKept(): void
    {
        $details = \JMac\Testing\Double::for(ValuesInterface::class);
        $failure = new ApplicationFailure('boom', 'Boom', true, $details);

        $failure->setSerializationContext(new WorkflowSerializationContext('ns', 'workflow-id'));

        \Testo\Assert::same($failure->getDetails(), $details);
    }

    #[\Testo\Test]
    public function testBindSerializationContextFindsFailureBehindPlainException(): void
    {
        $context = new WorkflowSerializationContext('ns', 'workflow-id');
        $failure = new ApplicationFailure('inner', 'Inner', true, EncodedValues::fromValues(['detail']));

        TemporalFailure::bindSerializationContext(new \RuntimeException('plain', 0, $failure), $context);

        \Testo\Assert::equals($failure->getDetails()->getSerializationContext(), $context);
    }
}
