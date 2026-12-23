<?php

declare(strict_types=1);

namespace Example\Late;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Late
{
    #[WorkflowMethod]
    public function run()
    {
        $steps = Workflow::newActivityStub(Steps::class, ActivityOptions::new()->withStartToCloseTimeout(5));
        $quick = yield $steps->flag();
        if ($quick) {
            return 'quick';
        }
        for ($i = 1; $i <= 9; $i++) {
            yield $steps->charge($i);
        }

        return match ($i) {
            1 => 'one',
        };
    }
}
