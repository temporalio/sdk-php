<?php

declare(strict_types=1);

namespace App\Real;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

abstract class ShippedOrder
{
    protected int $count = 0;

    protected function ship(bool $isQueued): \Generator
    {
        if ($isQueued) {
            $queued = ActivityOptions::new()->withTaskQueue($this->queue());
            yield Workflow::newActivityStub($this->activities(), $queued)->order();

            return;
        }

        yield Workflow::newActivityStub($this->activities(), ActivityOptions::new()->withStartToCloseTimeout(5))->order();
    }

    private function activities(): string
    {
        return ShopActivity::class;
    }

    private function queue(): string
    {
        if (\is_string(config('queue'))) {
            ++$this->count;
        }

        return 'queue';
    }
}

#[WorkflowInterface]
final class HiddenHelpersWorkflow extends ShippedOrder
{
    #[WorkflowMethod]
    public function run(bool $isQueued)
    {
        yield from $this->ship($isQueued);

        return $isQueued ? $this->queue() : $this->activities();
    }

    private function activities(): string
    {
        return 'orders';
    }

    private function queue(): string
    {
        if (\is_string(config('queue'))) {
            return 'default';
        }

        return 'other';
    }
}
