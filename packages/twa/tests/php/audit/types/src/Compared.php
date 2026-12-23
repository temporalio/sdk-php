<?php

declare(strict_types=1);

namespace Example\Types;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Compared
{
    #[WorkflowMethod]
    public function run(int $code, string $plan)
    {
        $checker = Workflow::newActivityStub(Checker::class, ActivityOptions::new()->withStartToCloseTimeout(10));
        $level = yield $checker->level();
        if ($level > 100) {
            yield $checker->high();
        }
        $status = yield $checker->status();
        if (in_array($status, ['paid', 'free'], true)) {
            yield $checker->paid();
        }
        if ($code === 42) {
            yield $checker->alarm();
        }
        switch ($plan) {
            case 'vip':
                yield $checker->vip();
        }

        return 1;
    }
}
