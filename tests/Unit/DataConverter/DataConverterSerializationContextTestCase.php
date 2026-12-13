<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Unit\DataConverter;

use Temporal\Api\Common\V1\Payload;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\EncodingKeys;
use Temporal\DataConverter\NullConverter;
use Temporal\DataConverter\PayloadConverterInterface;
use Temporal\DataConverter\SerializationContext;
use Temporal\DataConverter\SerializationContextAwareInterface;
use Temporal\DataConverter\Type;
use Temporal\DataConverter\WorkflowSerializationContext;
use Temporal\Tests\Unit\AbstractUnit;

#[\Testo\Codecov\Covers(DataConverter::class)]
final class DataConverterSerializationContextTestCase extends AbstractUnit
{
    #[\Testo\Test]
    public function testWithNewContextReturnsDifferentInstance(): void
    {
        $converter = new DataConverter(new NullConverter());
        $context = new WorkflowSerializationContext('default', 'wf-1');

        \Testo\Assert::notSame($converter->withSerializationContext($context), $converter);
    }

    #[\Testo\Test]
    public function testWithIdenticalContextReturnsSameInstance(): void
    {
        $context = new WorkflowSerializationContext('default', 'wf-1');
        $converter = (new DataConverter(new NullConverter()))->withSerializationContext($context);

        \Testo\Assert::same($converter->withSerializationContext($context), $converter);
    }

    #[\Testo\Test]
    public function testAwarePayloadConverterIsRewrappedWithContext(): void
    {
        $aware = new RecordingAwarePayloadConverter();
        $converter = new DataConverter($aware);
        $context = new WorkflowSerializationContext('default', 'wf-1');

        $bound = $converter->withSerializationContext($context);
        $bound->toPayload('value');

        \Testo\Assert::null($aware->lastUsedContext);
    }

    #[\Testo\Test]
    public function testPlainPayloadConverterIsLeftIntact(): void
    {
        $plain = new RecordingPlainPayloadConverter();
        $aware = new RecordingAwarePayloadConverter();
        $converter = new DataConverter($plain, $aware);
        $context = new WorkflowSerializationContext('default', 'wf-1');

        $bound = $converter->withSerializationContext($context);
        $bound->toPayload('value');

        \Testo\Assert::same($plain->callCount, 1);
    }

    #[\Testo\Test]
    public function testReWrappedConverterReceivesContextAtConversionTime(): void
    {
        $aware = new RecordingAwarePayloadConverter();
        $converter = new DataConverter($aware);
        $context = new WorkflowSerializationContext('default', 'wf-1');

        $bound = $converter->withSerializationContext($context);
        $bound->toPayload('value');

        $rewrapped = $aware->lastClone;
        \Testo\Assert::notNull($rewrapped);
        \Testo\Assert::same($rewrapped->boundContext, $context);
        \Testo\Assert::same($rewrapped->callCount, 1);
    }
}

final class RecordingAwarePayloadConverter implements PayloadConverterInterface, SerializationContextAwareInterface
{
    public ?SerializationContext $boundContext = null;
    public ?SerializationContext $lastUsedContext = null;
    public int $callCount = 0;
    public ?self $lastClone = null;

    public function withSerializationContext(?SerializationContext $context): static
    {
        $clone = clone $this;
        $clone->boundContext = $context;
        $this->lastClone = $clone;
        return $clone;
    }

    public function getSerializationContext(): ?SerializationContext
    {
        return $this->boundContext;
    }

    public function getEncodingType(): string
    {
        return EncodingKeys::METADATA_ENCODING_RAW;
    }

    public function toPayload($value): ?Payload
    {
        ++$this->callCount;
        $this->lastUsedContext = $this->boundContext;

        return new Payload();
    }

    public function fromPayload(Payload $payload, Type $type)
    {
        return null;
    }
}

final class RecordingPlainPayloadConverter implements PayloadConverterInterface
{
    public int $callCount = 0;

    public function getEncodingType(): string
    {
        return EncodingKeys::METADATA_ENCODING_NULL;
    }

    public function toPayload($value): ?Payload
    {
        ++$this->callCount;

        return null;
    }

    public function fromPayload(Payload $payload, Type $type)
    {
        return null;
    }
}
