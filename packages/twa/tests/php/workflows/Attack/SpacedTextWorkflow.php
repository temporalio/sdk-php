<?php

declare(strict_types=1);

namespace App\Attack;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SpacedTextWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $name = yield $shop->order();
        if ($name === 'a b') {
            return;
        }
        if ($name === 'a  b') {
            yield $shop->ship();
        }
    }
}
