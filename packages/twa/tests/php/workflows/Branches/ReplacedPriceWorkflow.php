<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReplacedPriceWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $price = yield $shop->price();
        $next = yield $shop->price();
        if ($price > 99.5) {
            yield $shop->refund();
        }
        $this->replace($price, $next);
        if ($price > 99.5) {
            yield $shop->ship();
        }
    }

    private function replace(float &$price, float $next): void
    {
        $price = $next;
    }
}
