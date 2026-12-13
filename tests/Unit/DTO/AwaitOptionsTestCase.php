<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Unit\DTO;

use Carbon\CarbonInterval;
use Temporal\Workflow\AwaitOptions;
use Temporal\Workflow\TimerOptions;

final class AwaitOptionsTestCase
{
    #[\Testo\Test]
    public function testIntervalIsParsedFromSeconds(): void
    {
        $options = AwaitOptions::new(42);

        \Testo\Assert::same(CarbonInterval::make($options->interval)?->totalSeconds, 42.0);
        \Testo\Assert::null($options->options);
    }

    #[\Testo\Test]
    public function testIntervalAcceptsDateInterval(): void
    {
        $options = AwaitOptions::new(CarbonInterval::minutes(3));

        \Testo\Assert::same(CarbonInterval::make($options->interval)?->totalSeconds, 180.0);
    }

    #[\Testo\Test]
    public function testWithTimerOptionsIsImmutable(): void
    {
        $options = AwaitOptions::new(5);
        $timerOptions = TimerOptions::new()->withSummary('test summary');

        $result = $options->withTimerOptions($timerOptions);

        \Testo\Assert::notSame($result, $options);
        \Testo\Assert::null($options->options);
        \Testo\Assert::same($result->options, $timerOptions);
        \Testo\Assert::same($result->interval, $options->interval);
    }

    #[\Testo\Test]
    public function testWithIntervalIsImmutable(): void
    {
        $timerOptions = TimerOptions::new()->withSummary('test summary');
        $options = AwaitOptions::new(5, $timerOptions);

        $result = $options->withInterval(10);

        \Testo\Assert::notSame($result, $options);
        \Testo\Assert::same(CarbonInterval::make($options->interval)?->totalSeconds, 5.0);
        \Testo\Assert::same(CarbonInterval::make($result->interval)?->totalSeconds, 10.0);
        \Testo\Assert::same($result->options, $timerOptions);
    }
}
