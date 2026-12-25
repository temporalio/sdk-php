<?php

declare(strict_types=1);

namespace App\Claims;

use App\Branches\Shop;
use App\Constructs\Suit;
use Carbon\CarbonImmutable;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AssumedErrorsWorkflow
{
    private int $count = 0;

    #[WorkflowMethod]
    public function run(string $form)
    {
        static $calls = 0, $names;
        $order = yield Shop::activities()->order();
        switch ($form) {
            case 'binary':
                return $order + 1;
            case 'unary':
                return -$order;
            case 'compound':
                $total = $order;
                $total *= 2;
                break;
            case 'division':
                return $order / 2;
            case 'shift':
                return $order << 1;
            case 'constructor':
                return new \DateTimeImmutable($order);
            case 'method':
                return (new \DateTimeImmutable())->modify($order);
            case 'static method':
                return CarbonImmutable::parse($order);
            case 'timer':
                yield Workflow::timer($order);
                break;
            case 'unset':
                unset($order['a']);
                break;
            case 'function':
                return \array_chunk($order, 2);
            case 'no source':
                return config();
            case 'accepted':
                return \strlen($order);
            case 'count':
                return \count($order);
            case 'format':
                return \sprintf($order, 1);
            case 'enum':
                return Suit::from($order);
            case 'static number':
                $calls++;
                break;
            case 'static array':
                $names['a'] = 1;
                break;
            case 'property':
                $this->count = $order;
                break;
            case 'argument':
                return $this->twice($order);
            case 'callback':
                yield Shop::activities()->order()->then(static fn(array $row) => Shop::activities()->refund());
                break;
            case 'object':
                $order->paid = true;
                break;
            case 'class':
                return new \ReflectionClass($order);
        }

        return null;
    }

    private function twice(int $number): int
    {
        return $number * 2;
    }
}
