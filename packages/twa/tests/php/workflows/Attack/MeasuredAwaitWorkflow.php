<?php

declare(strict_types=1);

namespace App\Attack;

use App\Branches\Shop;
use Temporal\Workflow;
use Temporal\Workflow\UpdateMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class MeasuredAwaitWorkflow
{
    private float $level = 0.0;

    private int $count = 0;

    #[UpdateMethod]
    public function change()
    {
        $this->level = yield Shop::activities()->price();

        return 'p1';
    }

    #[WorkflowMethod]
    public function run()
    {
        $k = 0;
        yield Workflow::await(fn (): bool => ($this->count < 0 ? $k < 1 : $this->level > 1.0));

        return [$k, $this->count];
    }
}
