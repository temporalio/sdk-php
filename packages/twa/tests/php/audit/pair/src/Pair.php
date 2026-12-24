<?php

declare(strict_types=1);

namespace Example\Pair;

use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Pair
{
    private int $done = 0;

    #[WorkflowMethod]
    public function run(int $size)
    {
        $steps = Workflow::newActivityStub(Steps::class, ActivityOptions::new()->withStartToCloseTimeout(5));
        Workflow::async(function () use ($steps) {
            try {
                yield $steps->left();
            } catch (ActivityFailure) {
            }
            $this->done++;
        });
        Workflow::async(function () use ($steps) {
            try {
                yield $steps->right();
            } catch (ActivityFailure) {
            }
            $this->done++;
        });
        yield Workflow::await(fn(): bool => $this->done > 0);
        $share = intdiv($size, 2 - $this->done);
        yield Workflow::await(fn(): bool => $this->done === 2);

        return $share;
    }
}
