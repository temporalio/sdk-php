<?php

declare(strict_types=1);

namespace App\Real;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class BatchWorkflow extends BatchedWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return yield from $this->process();
    }

    protected function activities(): string
    {
        return ShopActivity::class;
    }

    protected function batch(object $activities, int $offset): mixed
    {
        return $activities->batch($offset);
    }
}
