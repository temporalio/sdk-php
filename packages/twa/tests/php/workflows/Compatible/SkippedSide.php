<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;

#[Workflow\WorkflowInterface]
final class SkippedSide
{
    #[Workflow\WorkflowMethod('Example')]
    public function run()
    {
        $value = yield Workflow::sideEffect(fn() => \strlen('é'));
        if ($value === 1) {
            yield Workflow::executeActivity('a', [1], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
        } else {
            yield Workflow::executeActivity('b', [1], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
        }
        yield Workflow::executeActivity('c', [1], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
    }
}
