<?php

declare(strict_types=1);

namespace App\Options;

use Temporal\Common\SideEffectOptions;
use Temporal\Workflow;
use Temporal\Workflow\AwaitOptions;
use Temporal\Workflow\TimerOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SmallOptionsWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $timer = TimerOptions::new()->withSummary('summary');
        yield Workflow::timer(1, $timer);
        $options = AwaitOptions::new(5)->withInterval(2)->withTimerOptions(TimerOptions::new());
        $isMet = yield Workflow::awaitWithTimeout($options, static fn(): bool => false);

        return [$isMet, yield Workflow::sideEffect(static fn(): int => 1, SideEffectOptions::new()->withSummary('summary'))];
    }
}
