<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;

#[Workflow\WorkflowInterface]
final class OldCancelOrder
{
    #[Workflow\WorkflowMethod('Flow')]
    public function run(bool $timers)
    {
        $first = Workflow::async(function () use ($timers) {
            if ($timers) {
                yield Workflow::timer(1);
            } else {
                yield Workflow::executeActivity('a', [1], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
            }
        });
        yield Workflow::await(fn() => true);
        $second = Workflow::async(function () use ($timers) {
            if ($timers) {
                yield Workflow::timer(2);
            } else {
                yield Workflow::executeActivity('a', [2], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
            }
        });
        yield Workflow::executeActivity('c', [1], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
        $first->cancel();
        $second->cancel();
        yield Workflow::await(fn() => false);
    }
}
