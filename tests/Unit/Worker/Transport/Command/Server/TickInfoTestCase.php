<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Worker\Transport\Command\Server;

use Temporal\Tests\Unit\AbstractUnit;
use Temporal\Worker\Transport\Command\Server\TickInfo;
use Temporal\Workflow\WorkflowInfo;

#[\Testo\Codecov\Covers(TickInfo::class)]
final class TickInfoTestCase extends AbstractUnit
{
    #[\Testo\Test]
    public function testApplyToCopiesHistoryAndContinueAsNew(): void
    {
        $info = new WorkflowInfo();
        $tick = new TickInfo(
            time: new \DateTimeImmutable('2026-01-01T00:00:00+00:00'),
            historyLength: 42,
            historySize: 1024,
            continueAsNewSuggested: true,
        );

        $tick->applyTo($info);

        \Testo\Assert::same($info->historyLength, 42);
        \Testo\Assert::same($info->historySize, 1024);
        \Testo\Assert::true($info->shouldContinueAsNew);
    }

    #[\Testo\Test]
    public function testApplyToOverwritesPreviousValues(): void
    {
        $info = new WorkflowInfo();
        $info->historyLength = 99;
        $info->historySize = 99;
        $info->shouldContinueAsNew = true;

        (new TickInfo(time: new \DateTimeImmutable('2026-01-01T00:00:00+00:00')))->applyTo($info);

        \Testo\Assert::same($info->historyLength, 0);
        \Testo\Assert::same($info->historySize, 0);
        \Testo\Assert::false($info->shouldContinueAsNew);
    }
}
