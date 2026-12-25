<?php

declare(strict_types=1);

namespace App\Attack;

use App\Branches\Shop;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TruthyAwaitWorkflow
{
    private $code = null;

    private bool $changed = false;

    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $this->code = yield $shop->order();
        $scope = Workflow::async(function () use ($shop) {
            yield Workflow::await(fn() => $this->code);
            if ($this->changed) {
                yield $shop->ship();
            }
        });
        $this->changed = true;
        yield $scope;
    }
}
