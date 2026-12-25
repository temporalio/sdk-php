<?php

declare(strict_types=1);

namespace App\Semantics;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class GeneratorInBranchesWorkflow
{
    #[WorkflowMethod]
    public function run(bool $isFast)
    {
        $shipping = $this->ship();
        if ($isFast) {
            yield $shipping;
        } else {
            yield Shop::activities()->refund();
            yield $shipping;
        }
    }

    private function ship()
    {
        yield Shop::activities()->ship();
    }
}
