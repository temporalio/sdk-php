<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Unit\Exception\Failure;

use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\EncodedValues;
use Temporal\DataConverter\WorkflowSerializationContext;
use Temporal\Exception\Failure\ApplicationFailure;

final class TemporalFailureSerializationContextTestCase
{
    #[\Testo\Test]
    public function testContextPropagatesToDetailsAndDirectCause(): void
    {
        $cause = new ApplicationFailure('cause', 'T', true, EncodedValues::fromValues(['cause']));
        $outer = new ApplicationFailure('outer', 'T', true, EncodedValues::fromValues(['outer']), previous: $cause);

        $context = new WorkflowSerializationContext('default', 'wf-1');
        $outer->setSerializationContext($context);

        \Testo\Assert::same($outer->getSerializationContext(), $context);
        \Testo\Assert::same($cause->getSerializationContext(), $context);

        $converter = DataConverter::createDefault();
        $outer->setDataConverter($converter);
        $cause->setDataConverter($converter);

        \Testo\Assert::same(self::contextOfDetails($outer), $context);
        \Testo\Assert::same(self::contextOfDetails($cause), $context);
    }

    #[\Testo\Test]
    public function testContextWalksPastNonTemporalCause(): void
    {
        $cause = new ApplicationFailure('cause', 'T', true, EncodedValues::fromValues(['cause']));
        $wrapper = new \RuntimeException('wrapper', 0, $cause);

        $outer = new ApplicationFailure('outer', 'T', true, EncodedValues::fromValues(['outer']), previous: $wrapper);

        $context = new WorkflowSerializationContext('default', 'wf-1');
        $outer->setSerializationContext($context);

        \Testo\Assert::same($outer->getSerializationContext(), $context);
        \Testo\Assert::same($cause->getSerializationContext(), $context);

        $converter = DataConverter::createDefault();
        $outer->setDataConverter($converter);
        $cause->setDataConverter($converter);

        \Testo\Assert::same(self::contextOfDetails($outer), $context);
        \Testo\Assert::same(self::contextOfDetails($cause), $context);
    }

    #[\Testo\Test]
    public function testContextThenConverterLeavesDetailsWithContext(): void
    {
        $failure = new ApplicationFailure('e', 'T', true, EncodedValues::fromValues(['x']));
        $context = new WorkflowSerializationContext('default', 'wf-order');

        $failure->setSerializationContext($context);
        $failure->setDataConverter(DataConverter::createDefault());

        \Testo\Assert::same(self::contextOfDetails($failure), $context);
    }

    #[\Testo\Test]
    public function testConverterThenContextLeavesDetailsWithContext(): void
    {
        $failure = new ApplicationFailure('e', 'T', true, EncodedValues::fromValues(['x']));
        $context = new WorkflowSerializationContext('default', 'wf-order');

        $failure->setDataConverter(DataConverter::createDefault());
        $failure->setSerializationContext($context);

        \Testo\Assert::same(self::contextOfDetails($failure), $context);
    }

    private static function contextOfDetails(ApplicationFailure $failure): ?WorkflowSerializationContext
    {
        $context = $failure->getDetails()->getSerializationContext();
        \Testo\Assert::instanceOf($context, WorkflowSerializationContext::class);

        return $context;
    }
}
