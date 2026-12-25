<?php

declare(strict_types=1);

namespace App\Semantics;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class GeneratorOfEachRoundWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        for ($round = 0; $round < 2; $round++) {
            $shipping = $this->ship();
            yield $shipping;
        }
    }

    private function ship()
    {
        yield Shop::activities()->ship();
    }
}
