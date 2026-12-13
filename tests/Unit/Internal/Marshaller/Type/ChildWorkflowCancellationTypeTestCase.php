<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Marshaller\Type;

use Temporal\Internal\Marshaller\MarshallerInterface;
use Temporal\Internal\Marshaller\Type\ChildWorkflowCancellationType;
use Temporal\Workflow\ChildWorkflowCancellationType as Policy;

#[\Testo\Codecov\Covers(ChildWorkflowCancellationType::class)]
final class ChildWorkflowCancellationTypeTestCase
{
    private ChildWorkflowCancellationType $type;

    #[\Testo\Lifecycle\BeforeTest]
    protected function setUp(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $this->type = new ChildWorkflowCancellationType($marshaller);
    }

    #[\Testo\Test]
    public function testParseTrue(): void
    {
        \Testo\Assert::same($this->type->parse(true, null), Policy::WAIT_CANCELLATION_COMPLETED);
    }

    #[\Testo\Test]
    public function testParseFalse(): void
    {
        \Testo\Assert::same($this->type->parse(false, null), Policy::TRY_CANCEL);
    }

    #[\Testo\Test]
    public function testSerializeWaitCancellationCompleted(): void
    {
        \Testo\Assert::true($this->type->serialize(Policy::WAIT_CANCELLATION_COMPLETED));
    }

    #[\Testo\Test]
    public function testSerializeTryCancel(): void
    {
        \Testo\Assert::false($this->type->serialize(Policy::TRY_CANCEL));
    }

    #[\Testo\Test]
    public function testSerializeUnsupportedOption(): void
    {
        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('is currently not supported');

        $this->type->serialize(Policy::ABANDON);
    }
}
