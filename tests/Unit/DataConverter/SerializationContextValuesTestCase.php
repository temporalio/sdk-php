<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\DataConverter;

use Temporal\DataConverter\EncodedCollection;
use Temporal\DataConverter\EncodedValues;
use Temporal\DataConverter\Type;
use Temporal\DataConverter\WorkflowSerializationContext;
use Temporal\Tests\Unit\AbstractUnit;
use Temporal\Tests\Unit\DataConverter\Stub\ContextStampingConverter;

#[\Testo\Codecov\Covers(EncodedValues::class)]
#[\Testo\Codecov\Covers(EncodedCollection::class)]
final class SerializationContextValuesTestCase extends AbstractUnit
{
    #[\Testo\Test]
    public function testContextIsAppliedOnEncode(): void
    {
        $context = new WorkflowSerializationContext('default', 'wf-1');

        $values = EncodedValues::fromValues(['payload'], new ContextStampingConverter())
            ->withSerializationContext($context);

        $payload = $values->toPayloads()->getPayloads()[0];

        \Testo\Assert::same($payload->getMetadata()['ctx'], 'wf-1');
    }

    #[\Testo\Test]
    public function testContextIsAppliedOnDecode(): void
    {
        $context = new WorkflowSerializationContext('default', 'wf-7');
        $log = new \ArrayObject();

        $values = EncodedValues::fromValues(['payload'], new ContextStampingConverter())
            ->withSerializationContext($context);
        $payloads = $values->toPayloads();

        $decoded = EncodedValues::fromPayloads($payloads, new ContextStampingConverter($log))
            ->withSerializationContext($context);
        $decoded->getValue(0, Type::TYPE_STRING);

        \Testo\Assert::contains($log->getArrayCopy(), 'from:wf-7');
    }

    #[\Testo\Test]
    public function testWithSerializationContextIsImmutable(): void
    {
        $converter = new ContextStampingConverter();
        $original = EncodedValues::fromValues(['payload'], $converter);
        $context = new WorkflowSerializationContext('default', 'wf-1');

        $derived = $original->withSerializationContext($context);

        \Testo\Assert::notSame($derived, $original);
        \Testo\Assert::null($original->getSerializationContext());
        \Testo\Assert::same($derived->getSerializationContext(), $context);
    }

    #[\Testo\Test]
    public function testSetSerializationContextMutatesInPlace(): void
    {
        $context = new WorkflowSerializationContext('default', 'wf-1');
        $values = EncodedValues::fromValues(['payload'], new ContextStampingConverter());

        $values->setSerializationContext($context);

        \Testo\Assert::same($values->getSerializationContext(), $context);
        \Testo\Assert::same($values->toPayloads()->getPayloads()[0]->getMetadata()['ctx'], 'wf-1');
    }

    #[\Testo\Test]
    public function testNullContextDoesNotWrapConverter(): void
    {
        $log = new \ArrayObject();
        $values = EncodedValues::fromValues(['payload'], new ContextStampingConverter($log));

        $values->toPayloads();

        \Testo\Assert::iterable($log->getArrayCopy())->notContains('wrap:');
        \Testo\Assert::same(\array_filter(
            $log->getArrayCopy(),
            static fn(string $entry): bool => \str_starts_with($entry, 'wrap:'),
        ), []);
    }

    #[\Testo\Test]
    public function testSetSerializationContextInvalidatesEffectiveConverter(): void
    {
        $values = EncodedValues::fromValues(['payload'], new ContextStampingConverter());

        \Testo\Assert::same($values->toPayloads()->getPayloads()[0]->getMetadata()['ctx'], '');

        $values->setSerializationContext(new WorkflowSerializationContext('default', 'wf-2'));

        \Testo\Assert::same($values->toPayloads()->getPayloads()[0]->getMetadata()['ctx'], 'wf-2');
    }

    #[\Testo\Test]
    public function testEncodedCollectionCarriesContext(): void
    {
        $context = new WorkflowSerializationContext('default', 'wf-9');

        $collection = EncodedCollection::fromValues(['k' => 'payload'], new ContextStampingConverter())
            ->withSerializationContext($context);

        $payloads = $collection->toPayloadArray();

        \Testo\Assert::same($payloads['k']->getMetadata()['ctx'], 'wf-9');
    }
}
