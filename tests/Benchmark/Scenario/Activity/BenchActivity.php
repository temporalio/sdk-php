<?php

declare(strict_types=1);

namespace Temporal\Tests\Benchmark\Scenario\Activity;

use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityMethod;

#[ActivityInterface(prefix: self::PREFIX)]
final class BenchActivity
{
    public const PREFIX = 'BenchActivity.';

    #[ActivityMethod]
    public function echo(string $value): string
    {
        return $value;
    }

    #[ActivityMethod]
    public function fail(): void
    {
        throw new \RuntimeException('The activity failed');
    }
}
