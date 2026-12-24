<?php

declare(strict_types=1);

namespace App\Attack;

use App\Branches\Shop;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ChangedListWorkflow
{
    private $state = null;

    private bool $changed = false;

    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $state = yield $shop->order();
        $scope = Workflow::async(function () use ($shop) {
            yield Workflow::await(fn() => in_array($this->state, ['paid', 'sent'], true));
            if ($this->changed) {
                yield $shop->ship();
            }
        });
        $this->changed = true;
        $this->state = $state;
        yield $scope;
    }
}
