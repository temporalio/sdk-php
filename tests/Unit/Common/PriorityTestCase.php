<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Common;

use Temporal\Common\Priority;

final class PriorityTestCase
{
    #[\Testo\Test]
    public function testWithFairnessWeightValidValue(): void
    {
        $priority = Priority::new()->withFairnessWeight(1.0);

        \Testo\Assert::same($priority->fairnessWeight, 1.0);
    }

    #[\Testo\Test]
    public function testWithFairnessWeightMinBoundary(): void
    {
        $priority = Priority::new()->withFairnessWeight(0.001);

        \Testo\Assert::same($priority->fairnessWeight, 0.001);
    }

    #[\Testo\Test]
    public function testWithFairnessWeightMaxBoundary(): void
    {
        $priority = Priority::new()->withFairnessWeight(1000.0);

        \Testo\Assert::same($priority->fairnessWeight, 1000.0);
    }

    #[\Testo\Data\DataProvider('invalidFairnessWeightProvider')]
    #[\Testo\Test]
    public function testWithFairnessWeightThrowsOnInvalidValue(float $value): void
    {
        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('FairnessWeight must be in the range [0.001, 1000].');

        Priority::new()->withFairnessWeight($value);
    }

    public static function invalidFairnessWeightProvider(): iterable
    {
        return [
            'zero' => [0.0],
            'below minimum' => [0.0009],
            'negative' => [-1.0],
            'above maximum' => [1000.1],
            'large value' => [9999.0],
        ];
    }

    #[\Testo\Test]
    public function testWithFairnessWeightIsImmutable(): void
    {
        $original = Priority::new();
        $modified = $original->withFairnessWeight(5.0);

        \Testo\Assert::notSame($modified, $original);
        \Testo\Assert::same($original->fairnessWeight, 0.0);
        \Testo\Assert::same($modified->fairnessWeight, 5.0);
    }
}
