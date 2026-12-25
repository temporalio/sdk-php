<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LaterScopeWorkflow
{
    private $isPaid = false;

    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        yield Workflow::async(static function () use ($shop) {
            yield $shop->label();
        });
        yield Workflow::async(function () use ($shop) {
            $price = yield $shop->price();
            if ($price > 1.5) {
                yield $shop->ship();
            }
            if ($price > 1.5) {
                yield $shop->refund();
            }
            Workflow::async(function () use ($shop) {
                yield $shop->ship();
                $this->isPaid = true;
            });
            yield Workflow::await(fn() => $price > 2.5 && $this->isPaid);
        });
    }
}
