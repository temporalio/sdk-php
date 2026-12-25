<?php

declare(strict_types=1);

namespace App\Semantics;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class GeneratorAfterBranchWorkflow
{
    #[WorkflowMethod]
    public function run(bool $isFast)
    {
        $shipping = $this->ship();
        if ($isFast) {
            yield $shipping;
        }
        yield $shipping;
    }

    private function ship()
    {
        yield Shop::activities()->ship();
    }
}
