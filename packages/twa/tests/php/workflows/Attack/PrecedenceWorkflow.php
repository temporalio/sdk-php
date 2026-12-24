<?php

declare(strict_types=1);

namespace App\Attack;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class PrecedenceWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $code = yield $shop->order();
        switch ($code ?? 0) {
            case 1:
                return;
        }
        if ($code ?? 0 == 1) {
            yield $shop->ship();
        }
    }
}
