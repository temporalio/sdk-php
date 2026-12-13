<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Internal\ExternalStorage;

use Temporal\Client\ClientOptions;
use Temporal\Client\GRPC\BaseClient;
use Temporal\Client\GRPC\ServiceClientInterface;
use Temporal\DataConverter\DataConverterInterface;

/**
 * @internal
 */
final class ClientExternalStorage
{
    /**
     * @return array{DataConverterInterface, ServiceClientInterface}
     */
    public static function apply(
        ClientOptions $options,
        DataConverterInterface $converter,
        ServiceClientInterface $serviceClient,
    ): array {
        $runner = $options->externalStorage === null
            ? null
            : new ExternalStorageRunner($options->externalStorage, $options->namespace);

        if ($serviceClient instanceof BaseClient) {
            $serviceClient = $serviceClient->withExternalStorage($runner);
        } elseif ($runner !== null) {
            throw new \InvalidArgumentException(\sprintf(
                'External storage requires a service client that extends %s, %s given.',
                BaseClient::class,
                $serviceClient::class,
            ));
        }

        if ($runner === null) {
            return [$converter, $serviceClient];
        }

        return [new ExternalStorageDataConverter($converter, $runner), $serviceClient];
    }
}
