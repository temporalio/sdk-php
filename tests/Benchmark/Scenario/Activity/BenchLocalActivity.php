<?php

declare(strict_types=1);

namespace Temporal\Tests\Benchmark\Scenario\Activity;

use Temporal\Activity\ActivityMethod;
use Temporal\Activity\LocalActivityInterface;

#[LocalActivityInterface(prefix: 'BenchLocalActivity.')]
final class BenchLocalActivity
{
    #[ActivityMethod]
    public function echo(string $value): string
    {
        return $value;
    }
}
