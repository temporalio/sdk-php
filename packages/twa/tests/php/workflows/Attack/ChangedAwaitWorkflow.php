<?php

declare(strict_types=1);

namespace App\Attack;

use App\Branches\Shop;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ChangedAwaitWorkflow
{
    private float $price = 0.5;

    private bool $changed = false;

    private function isAbove(float $limit): bool
    {
        return $this->price > $limit;
    }

    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $scope = Workflow::async(function () use ($shop) {
            yield Workflow::await(fn() => $this->isAbove(1.5));
            if ($this->changed) {
                yield $shop->ship();
            }
        });
        $this->changed = true;
        $this->price = 2.5;
        yield $scope;
    }
}
